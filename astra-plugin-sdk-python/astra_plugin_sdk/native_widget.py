# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Copyright (C) 2026 Minice — https://minice.ai
"""The ``native_widgets`` capability: widgets on Astra's taskbar and the island,
drawn by Astra with GPUI from the building blocks you send.

A plugin declares ``[capabilities] native_widgets = true`` and lists its widgets
in ``[[native_widgets]]`` (an ``id``, a ``name``, the ``formats`` it draws). It
builds each widget's trees with GPUI's own names — ::

    from astra_plugin_sdk.native_widget import *

    bar = (
        div()
        .flex()
        .items_center()
        .gap(8)
        .px(12)
        .bg(linear_gradient(120, "#ff7a59", "#f2416b"))
        .child(icon("media-pause").size(16).text_color("#ffffff"))
        .child(text("16:05").text_size(15).font_weight(600).text_color("#ffffff"))
        .on_click("toggle")
    )
    timer = Widget("timer").bar_m(bar)

— and publishes the WHOLE set through ``self.native_widgets.publish([...])``
(a :class:`NativeWidgetPublisher`) whenever anything in it changes. The SDK
serves the daemon's ``NativeWidgetSubscribe`` stream from it. A click or a wheel
turn on an element with ``on_click`` / ``on_wheel`` arrives at
:meth:`Plugin.native_widget_action <astra_plugin_sdk.Plugin.native_widget_action>`;
the action ``"flyout"`` is Astra's own and opens the widget's ``flyout`` tree.

Every builder call changes the element and returns it, so calls chain. A child,
a hover look or a tree is copied when it is handed over: changing an element
afterwards does not change the tree it was put in.

Astra checks every tree (300 nodes, depth 24, 200 characters a text, 8 pictures
of at most 512 px and 1 MiB — PNG, JPEG or WebP) and refuses one that
breaks a rule whole; the reason is written to the plugin's log. Things that
change with time alone need no new tree: :func:`clock` shows the time, a
:func:`progress` with a ``per_second`` rate runs on by itself, ``pulse`` and
``spin`` loop.
"""

from __future__ import annotations

import asyncio
import json
import math
from dataclasses import dataclass
from typing import Any, AsyncIterator, Callable, Iterable, TypeVar, Union

from astra_plugin_sdk.proto import plugin_pb2

__all__ = [
    "VERSION",
    "FLYOUT",
    "Length",
    "relative",
    "auto",
    "LinearGradient",
    "Paint",
    "linear_gradient",
    "Style",
    "Styled",
    "Element",
    "Div",
    "Text",
    "Img",
    "Icon",
    "Canvas",
    "Progress",
    "Clock",
    "div",
    "text",
    "img",
    "icon",
    "canvas",
    "progress",
    "clock",
    "Widget",
    "WidgetAction",
    "NativeWidgetPublisher",
]

#: The tree format version Astra reads.
VERSION = 1

#: Astra's own action: opens the widget's ``flyout`` tree above it.
FLYOUT = "flyout"


def _num(value: float) -> float | None:
    """A number as the JSON carries it. Not finite becomes ``null``, which Astra
    refuses (as the Rust SDK writes it)."""
    number = float(value)
    return number if math.isfinite(number) else None


def _round_half_away(value: float) -> float:
    """Rust's ``f64::round``: halves away from zero (Python's ``round`` goes to even)."""
    if not math.isfinite(value):
        return value
    return float(math.floor(value + 0.5)) if value >= 0 else -float(math.floor(-value + 0.5))


def _percent(fraction: float) -> str:
    """A fraction as a percentage, to four decimals and with no trailing zeros (``0.3`` → ``30%``)."""
    p = _round_half_away(float(fraction) * 1_000_000.0) / 10_000.0
    written = repr(p)
    if written.endswith(".0"):
        written = written[:-2]
    return f"{written}%"


# ── Values ──────────────────────────────────────────────────────────────────


@dataclass(frozen=True)
class Length:
    """A length that is not plain pixels: a fraction of the parent (:func:`relative`)
    or as much as the content needs (:func:`auto`). Pixels are a plain number."""

    #: ``"fraction"`` or ``"auto"``.
    kind: str
    fraction: float = 0.0

    def _json(self) -> Any:
        if self.kind == "auto":
            return "auto"
        if self.fraction >= 1.0:
            return "full"
        return _percent(self.fraction)


#: Pixels (a number) or a :class:`Length`.
LengthLike = Union[float, Length]


def relative(fraction: float) -> Length:
    """A fraction of the parent's size: ``relative(1.0)`` is all of it."""
    return Length("fraction", float(fraction))


def auto() -> Length:
    """As much as the content needs."""
    return Length("auto")


def _length(value: LengthLike) -> Any:
    if isinstance(value, Length):
        return value._json()
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise TypeError(f"a length is pixels or relative(…)/auto(), not {type(value).__name__}")
    return _num(value)


@dataclass(frozen=True)
class LinearGradient:
    """A linear gradient at ``angle`` degrees, as CSS reads it (0 = towards the
    top, 90 = towards the right), from one colour to another."""

    angle: float
    from_: str
    to: str


#: A fill: a colour (``"#rrggbb"``, ``"#rrggbbaa"``, ``"#rgb"``, or one of
#: Astra's own that follow its theme: ``"ink"``, ``"ink_muted"``, ``"bg"``,
#: ``"hairline"``, ``"track"``, ``"success"``, ``"warning"``, ``"danger"``,
#: ``"info"``), or a :func:`linear_gradient`.
Paint = Union[str, LinearGradient]


def linear_gradient(angle: float, from_: str, to: str) -> LinearGradient:
    """A linear gradient at ``angle`` degrees (0 = towards the top, 90 = towards
    the right), from one colour to another."""
    return LinearGradient(float(angle), str(from_), str(to))


def _paint(paint: Paint) -> Any:
    if isinstance(paint, LinearGradient):
        return {"angle": _num(paint.angle), "from": paint.from_, "to": paint.to}
    if isinstance(paint, str):
        return paint
    raise TypeError(f"a paint is a colour string or linear_gradient(…), not {type(paint).__name__}")


# ── Style ───────────────────────────────────────────────────────────────────

_S = TypeVar("_S", bound="Styled")
_E = TypeVar("_E", bound="Element")


class Styled:
    """GPUI's styling calls, on every element and on a :class:`Style`. Each sets
    one entry of the look and returns the same object, so calls chain."""

    def _style_map(self) -> dict[str, Any]:
        raise NotImplementedError

    def _with(self: _S, key: str, value: Any) -> _S:
        self._style_map()[key] = value
        return self

    # Layout.
    def flex(self: _S) -> _S:
        """Lay the children out in a row. Without ``flex``, ``flex_row`` or
        ``flex_col`` they stack as blocks, as in GPUI."""
        return self._with("direction", "row")

    def flex_row(self: _S) -> _S:
        return self._with("direction", "row")

    def flex_col(self: _S) -> _S:
        return self._with("direction", "col")

    def flex_wrap(self: _S) -> _S:
        return self._with("wrap", True)

    def items_start(self: _S) -> _S:
        return self._with("items", "start")

    def items_center(self: _S) -> _S:
        return self._with("items", "center")

    def items_end(self: _S) -> _S:
        return self._with("items", "end")

    def items_stretch(self: _S) -> _S:
        return self._with("items", "stretch")

    def justify_start(self: _S) -> _S:
        return self._with("justify", "start")

    def justify_center(self: _S) -> _S:
        return self._with("justify", "center")

    def justify_end(self: _S) -> _S:
        return self._with("justify", "end")

    def justify_between(self: _S) -> _S:
        return self._with("justify", "between")

    def justify_around(self: _S) -> _S:
        return self._with("justify", "around")

    def gap(self: _S, px: float) -> _S:
        return self._with("gap", _num(px))

    def flex_1(self: _S) -> _S:
        return self._with("flex_1", True)

    def flex_none(self: _S) -> _S:
        return self._with("flex_none", True)

    def flex_grow(self: _S) -> _S:
        return self._with("flex_grow", True)

    def flex_shrink_0(self: _S) -> _S:
        return self._with("flex_shrink_0", True)

    # Spacing.
    def p(self: _S, px: float) -> _S:
        return self._with("p", _num(px))

    def px(self: _S, px: float) -> _S:
        return self._with("px", _num(px))

    def py(self: _S, px: float) -> _S:
        return self._with("py", _num(px))

    def pt(self: _S, px: float) -> _S:
        return self._with("pt", _num(px))

    def pr(self: _S, px: float) -> _S:
        return self._with("pr", _num(px))

    def pb(self: _S, px: float) -> _S:
        return self._with("pb", _num(px))

    def pl(self: _S, px: float) -> _S:
        return self._with("pl", _num(px))

    def mt(self: _S, px: float) -> _S:
        return self._with("mt", _num(px))

    def mr(self: _S, px: float) -> _S:
        return self._with("mr", _num(px))

    def mb(self: _S, px: float) -> _S:
        return self._with("mb", _num(px))

    def ml(self: _S, px: float) -> _S:
        return self._with("ml", _num(px))

    # Size and place.
    def w(self: _S, length: LengthLike) -> _S:
        return self._with("w", _length(length))

    def h(self: _S, length: LengthLike) -> _S:
        return self._with("h", _length(length))

    def size(self: _S, length: LengthLike) -> _S:
        """Width and height at once."""
        return self.w(length).h(length)

    def w_full(self: _S) -> _S:
        return self.w(relative(1.0))

    def h_full(self: _S) -> _S:
        return self.h(relative(1.0))

    def size_full(self: _S) -> _S:
        return self.size(relative(1.0))

    def min_w(self: _S, length: LengthLike) -> _S:
        return self._with("min_w", _length(length))

    def min_h(self: _S, length: LengthLike) -> _S:
        return self._with("min_h", _length(length))

    def max_w(self: _S, length: LengthLike) -> _S:
        return self._with("max_w", _length(length))

    def max_h(self: _S, length: LengthLike) -> _S:
        return self._with("max_h", _length(length))

    def relative(self: _S) -> _S:
        return self._with("position", "relative")

    def absolute(self: _S) -> _S:
        """Out of the flow, placed by ``top`` / ``right`` / ``bottom`` / ``left`` in its parent."""
        return self._with("position", "absolute")

    def top(self: _S, length: LengthLike) -> _S:
        return self._with("top", _length(length))

    def right(self: _S, length: LengthLike) -> _S:
        return self._with("right", _length(length))

    def bottom(self: _S, length: LengthLike) -> _S:
        return self._with("bottom", _length(length))

    def left(self: _S, length: LengthLike) -> _S:
        return self._with("left", _length(length))

    # Surface.
    def rounded(self: _S, px: float) -> _S:
        return self._with("rounded", _num(px))

    def rounded_full(self: _S) -> _S:
        """Round ends, however big the element is."""
        return self.rounded(999.0)

    def bg(self: _S, paint: Paint) -> _S:
        return self._with("bg", _paint(paint))

    def border(self: _S, px: float) -> _S:
        return self._with("border", _num(px))

    def border_color(self: _S, color: str) -> _S:
        return self._with("border_color", str(color))

    def opacity(self: _S, opacity: float) -> _S:
        return self._with("opacity", _num(opacity))

    def shadow_sm(self: _S) -> _S:
        return self._with("shadow", "sm")

    def shadow_md(self: _S) -> _S:
        return self._with("shadow", "md")

    def shadow_lg(self: _S) -> _S:
        return self._with("shadow", "lg")

    def overflow_hidden(self: _S) -> _S:
        return self._with("overflow_hidden", True)

    # Text.
    def text_size(self: _S, px: float) -> _S:
        return self._with("text_size", _num(px))

    def line_height(self: _S, px: float) -> _S:
        return self._with("line_height", _num(px))

    def text_color(self: _S, color: str) -> _S:
        return self._with("text_color", str(color))

    def font_weight(self: _S, weight: int) -> _S:
        """100–900; 400 is regular, 600 semibold."""
        return self._with("font_weight", int(weight))

    def font_mono(self: _S) -> _S:
        return self._with("font", "mono")

    def italic(self: _S) -> _S:
        return self._with("italic", True)

    def text_left(self: _S) -> _S:
        return self._with("text_align", "left")

    def text_center(self: _S) -> _S:
        return self._with("text_align", "center")

    def text_right(self: _S) -> _S:
        return self._with("text_align", "right")

    def truncate(self: _S) -> _S:
        """One line, cut with an ellipsis."""
        return self._with("truncate", True)

    def line_clamp(self: _S, lines: int) -> _S:
        """At most ``lines`` lines, the last cut with an ellipsis."""
        return self._with("line_clamp", int(lines))


class Style(Styled):
    """A look: what :class:`Styled`'s calls set. Also the argument of ``hover`` /
    ``active``: ``.hover(lambda s: s.bg("#ffffff1a"))``."""

    def __init__(self) -> None:
        self._map: dict[str, Any] = {}

    def _style_map(self) -> dict[str, Any]:
        return self._map

    def _json(self) -> dict[str, Any] | None:
        return dict(self._map) if self._map else None


def _look(look: Callable[[Style], Style]) -> Style:
    style = Style()
    result = look(style)
    # A function that styles the argument and forgets to return it still meant it.
    return style if result is None else result


# ── Elements ────────────────────────────────────────────────────────────────


class Element(Styled):
    """Any element of a tree."""

    _type = ""

    def __init__(self) -> None:
        self._key: str | None = None
        self._style = Style()

    def _style_map(self) -> dict[str, Any]:
        return self._style._map

    def key(self: _E, key: str) -> _E:
        """A name that stays with this element from one tree to the next."""
        self._key = str(key)
        return self

    def _base(self) -> dict[str, Any]:
        node: dict[str, Any] = {"type": self._type}
        if self._key is not None:
            node["key"] = self._key
        look = self._style._json()
        if look is not None:
            node["style"] = look
        return node

    def _node(self) -> dict[str, Any]:
        """This element as Astra reads it, a copy."""
        return self._base()


def _as_node(element: Element) -> dict[str, Any]:
    if not isinstance(element, Element):
        raise TypeError(f"a tree is made of elements (div(), text(…)…), not {type(element).__name__}")
    return element._node()


class Div(Element):
    """A box: its children in a row with ``flex``, in a column with ``flex_col``."""

    _type = "div"

    def __init__(self) -> None:
        super().__init__()
        self._hover: Style | None = None
        self._active: Style | None = None
        self._on_click: str | None = None
        self._on_wheel: str | None = None
        self._pulse: int | None = None
        self._children: list[dict[str, Any]] = []

    def child(self, child: Element) -> "Div":
        self._children.append(_as_node(child))
        return self

    def children(self, children: Iterable[Element]) -> "Div":
        self._children.extend(_as_node(c) for c in children)
        return self

    def hover(self, look: Callable[[Style], Style]) -> "Div":
        """The look under the pointer: ``.hover(lambda s: s.bg("#ffffff1a"))``."""
        self._hover = _look(look)
        return self

    def active(self, look: Callable[[Style], Style]) -> "Div":
        """The look while pressed."""
        self._active = _look(look)
        return self

    def on_click(self, action: str) -> "Div":
        """A click sends ``action`` to the plugin (:data:`FLYOUT` opens the flyout instead)."""
        self._on_click = str(action)
        return self

    def on_wheel(self, action: str) -> "Div":
        """A turn of the wheel sends ``action`` with a value: +1 a notch up, -1 a notch down."""
        self._on_wheel = str(action)
        return self

    def pulse(self, ms: int) -> "Div":
        """Fades in and out every ``ms`` milliseconds (200–20000)."""
        self._pulse = int(ms)
        return self

    def _node(self) -> dict[str, Any]:
        node = self._base()
        hover = self._hover._json() if self._hover is not None else None
        if hover is not None:
            node["hover"] = hover
        active = self._active._json() if self._active is not None else None
        if active is not None:
            node["active"] = active
        if self._on_click is not None:
            node["on_click"] = self._on_click
        if self._on_wheel is not None:
            node["on_wheel"] = self._on_wheel
        if self._pulse is not None:
            node["pulse"] = self._pulse
        if self._children:
            node["children"] = list(self._children)
        return node


def div() -> Div:
    return Div()


class Text(Element):
    """A line (or a few) of text."""

    _type = "text"

    def __init__(self, text: str) -> None:
        super().__init__()
        self._text = str(text)
        self._pulse: int | None = None

    def pulse(self, ms: int) -> "Text":
        self._pulse = int(ms)
        return self

    def _node(self) -> dict[str, Any]:
        node = self._base()
        node["text"] = self._text
        if self._pulse is not None:
            node["pulse"] = self._pulse
        return node


def text(text: str) -> Text:
    return Text(text)


class Img(Element):
    """A picture the widget sends with itself (:meth:`Widget.image`), by its name."""

    _type = "img"

    def __init__(self, src: str) -> None:
        super().__init__()
        self._src = str(src)
        self._fit: str | None = None
        self._pulse: int | None = None

    def object_cover(self) -> "Img":
        """Fill the box, cropping (the default)."""
        self._fit = "cover"
        return self

    def object_contain(self) -> "Img":
        """All of it inside the box."""
        self._fit = "contain"
        return self

    def object_fill(self) -> "Img":
        """Stretched to the box."""
        self._fit = "fill"
        return self

    def pulse(self, ms: int) -> "Img":
        self._pulse = int(ms)
        return self

    def _node(self) -> dict[str, Any]:
        node = self._base()
        node["src"] = self._src
        if self._fit is not None:
            node["fit"] = self._fit
        if self._pulse is not None:
            node["pulse"] = self._pulse
        return node


def img(src: str) -> Img:
    return Img(src)


class Icon(Element):
    """One of Astra's icons by name (``"media-play"``, ``"media-pause"``, ``"music"``,
    ``"droplet"``…), coloured by ``text_color`` and sized by ``size``."""

    _type = "icon"

    def __init__(self, name: str) -> None:
        super().__init__()
        self._name = str(name)
        self._spin: int | None = None
        self._pulse: int | None = None

    def spin(self, ms: int) -> "Icon":
        """One turn every ``ms`` milliseconds (200–20000)."""
        self._spin = int(ms)
        return self

    def pulse(self, ms: int) -> "Icon":
        self._pulse = int(ms)
        return self

    def _node(self) -> dict[str, Any]:
        node = self._base()
        node["name"] = self._name
        if self._spin is not None:
            node["spin"] = self._spin
        if self._pulse is not None:
            node["pulse"] = self._pulse
        return node


def icon(name: str) -> Icon:
    return Icon(name)


class Canvas(Element):
    """Shapes drawn from SVG path data (``M L H V C Q A Z``, absolute and
    relative), in the canvas's own pixels: rings, curves, bars, sparklines."""

    _type = "canvas"

    def __init__(self) -> None:
        super().__init__()
        self._paths: list[dict[str, Any]] = []

    def fill(self, d: str, paint: Paint) -> "Canvas":
        """``d`` filled with ``paint``."""
        self._paths.append({"d": str(d), "color": _paint(paint)})
        return self

    def stroke(self, d: str, width: float, paint: Paint) -> "Canvas":
        """``d`` stroked ``width`` px wide with ``paint``."""
        self._paths.append({"d": str(d), "stroke": _num(width), "color": _paint(paint)})
        return self

    def dashed(self, d: str, width: float, paint: Paint, dash: Iterable[float]) -> "Canvas":
        """``d`` stroked in dashes: ``dash`` is on, off, on, off… in px (at most 8 values)."""
        self._paths.append(
            {"d": str(d), "stroke": _num(width), "color": _paint(paint), "dash": [_num(v) for v in dash]}
        )
        return self

    def _node(self) -> dict[str, Any]:
        node = self._base()
        node["paths"] = list(self._paths)
        return node


def canvas() -> Canvas:
    return Canvas()


class Progress(Element):
    """A bar filled to ``value`` (0–1). With ``per_second``, Astra runs it on by
    itself (a timer, a track's position) until the next tree."""

    _type = "progress"

    def __init__(self, value: float) -> None:
        super().__init__()
        self._value = float(value)
        self._per_second = 0.0
        self._fill: Any = "ink"

    def per_second(self, rate: float) -> "Progress":
        """How much of the bar a second adds (negative counts down), -10 to 10."""
        self._per_second = float(rate)
        return self

    def fill(self, paint: Paint) -> "Progress":
        """The filled part's paint (the bar's own ``bg`` is its track)."""
        self._fill = _paint(paint)
        return self

    def _node(self) -> dict[str, Any]:
        node = self._base()
        node["value"] = _num(self._value)
        if self._per_second != 0.0:
            node["per_second"] = _num(self._per_second)
        node["fill"] = self._fill
        return node


def progress(value: float) -> Progress:
    return Progress(value)


class Clock(Element):
    """The time now in ``format`` (strftime: ``"%H:%M"``, ``"%a %d"``), kept current by Astra."""

    _type = "clock"

    def __init__(self, format: str) -> None:
        super().__init__()
        self._format = str(format)

    def _node(self) -> dict[str, Any]:
        node = self._base()
        node["format"] = self._format
        return node


def clock(format: str) -> Clock:
    return Clock(format)


# ── A widget and its set ────────────────────────────────────────────────────


class Widget:
    """One widget: a tree for each format it draws, and the pictures they name.
    The ``id`` and the formats are the ones its ``[[native_widgets]]`` entry lists."""

    def __init__(self, id: str) -> None:
        self.id = str(id)
        self._trees: dict[str, dict[str, Any]] = {}
        self.images: dict[str, bytes] = {}

    def bar_s(self, tree: Element) -> "Widget":
        """48 × 48 on the taskbar."""
        return self._tree("bar.s", tree)

    def bar_m(self, tree: Element) -> "Widget":
        """120 × 48 on the taskbar."""
        return self._tree("bar.m", tree)

    def bar_l(self, tree: Element) -> "Widget":
        """240 × 48 on the taskbar."""
        return self._tree("bar.l", tree)

    def island_s(self, tree: Element) -> "Widget":
        """124 × 128 on the island's Home: 2 × 2 of its cells."""
        return self._tree("island.s", tree)

    def island_m(self, tree: Element) -> "Widget":
        """256 × 128 on the island's Home: 4 × 2 of its cells."""
        return self._tree("island.m", tree)

    def island_l(self, tree: Element) -> "Widget":
        """256 × 264 on the island's Home: 4 × 4 of its cells."""
        return self._tree("island.l", tree)

    def flyout(self, tree: Element) -> "Widget":
        """320 wide, opened above the widget on the bar (beside it on the island)
        by the action :data:`FLYOUT`; its root's ``h`` (80–480) is its height."""
        return self._tree("flyout", tree)

    def _tree(self, format: str, tree: Element) -> "Widget":
        self._trees[format] = _as_node(tree)
        return self

    def image(self, name: str, data: bytes) -> "Widget":
        """A picture an ``img(name)`` shows: PNG, JPEG or WebP bytes, at most 512 px a side."""
        self.images[str(name)] = bytes(data)
        return self

    def tree_json(self) -> str:
        """The trees as Astra reads them: ``{"v": 1, "trees": {format: node}}``."""
        # Sorted, compact and unescaped: the bytes the Rust SDK writes for the same widget.
        return json.dumps(
            {"v": VERSION, "trees": self._trees},
            sort_keys=True,
            separators=(",", ":"),
            ensure_ascii=False,
        )

    def to_proto(self) -> Any:
        """The ``PluginNativeWidget`` this widget is on the wire."""
        return plugin_pb2.PluginNativeWidget(id=self.id, tree_json=self.tree_json(), images=dict(self.images))


@dataclass
class WidgetAction:
    """A click or a wheel turn on a widget."""

    widget_id: str
    #: The ``on_click`` / ``on_wheel`` name.
    action: str
    #: A wheel turn's notches (+ up, - down); ``None`` for a click.
    value: float | None = None

    @classmethod
    def from_proto(cls, msg: Any) -> "WidgetAction":
        return cls(
            widget_id=msg.widget_id,
            action=msg.action,
            value=msg.value if msg.HasField("value") else None,
        )


def _widget_proto(widget: Any) -> Any:
    if isinstance(widget, Widget):
        return widget.to_proto()
    if isinstance(widget, plugin_pb2.PluginNativeWidget):
        return widget
    raise TypeError(f"expected a Widget, got {type(widget).__name__}")


class NativeWidgetPublisher:
    """What the plugin draws now, served as the ``NativeWidgetSubscribe`` stream.

    ``publish`` may be called from any coroutine on the plugin's loop, as often
    as anything changes; the subscriber always reads the latest whole set.
    """

    def __init__(self) -> None:
        self._latest = plugin_pb2.PluginNativeWidgets()
        self._version = 0
        self._changed: asyncio.Condition | None = None

    def _condition(self) -> asyncio.Condition:
        if self._changed is None:
            self._changed = asyncio.Condition()
        return self._changed

    def publish(self, widgets: Iterable[Widget]) -> None:
        """Replace every widget's trees. A widget left out shows nothing until it
        is sent again. Publishing faster than about ten times a second is fine:
        Astra reads the latest."""
        self._latest = plugin_pb2.PluginNativeWidgets(widgets=[_widget_proto(w) for w in widgets])
        self._version += 1
        changed = self._condition()

        async def notify() -> None:
            async with changed:
                changed.notify_all()

        try:
            asyncio.get_running_loop().create_task(notify())
        except RuntimeError:
            # No loop yet (published before the plugin started): the first
            # subscriber reads the latest set anyway.
            pass

    @property
    def latest(self) -> Any:
        """The latest set (a ``PluginNativeWidgets``), as Astra will receive it."""
        return self._latest

    async def stream(self) -> AsyncIterator[Any]:
        """The latest set now, then on every publish."""
        changed = self._condition()
        seen = self._version
        yield self._latest
        while True:
            async with changed:
                await changed.wait_for(lambda: self._version != seen)
            seen = self._version
            yield self._latest
