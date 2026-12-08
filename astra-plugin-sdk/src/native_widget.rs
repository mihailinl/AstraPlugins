// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

//! The `native_widgets` capability: widgets on Astra's taskbar and the island,
//! drawn by Astra with GPUI from the building blocks you send.
//!
//! A plugin declares `[capabilities] native_widgets = true` and lists its
//! widgets in `[[native_widgets]]` (an `id`, a `name`, the `formats` it draws).
//! It builds each widget's trees with GPUI's own names —
//!
//! ```
//! use astra_plugin_sdk::native_widget::*;
//!
//! let bar = div()
//!     .flex()
//!     .items_center()
//!     .gap(8.0)
//!     .px(12.0)
//!     .bg(linear_gradient(120.0, "#ff7a59", "#f2416b"))
//!     .child(icon("media-pause").size(16.0).text_color("#ffffff"))
//!     .child(text("16:05").text_size(15.0).font_weight(600).text_color("#ffffff"))
//!     .on_click("toggle");
//! let timer = Widget::new("timer").bar_m(bar);
//! ```
//!
//! — and publishes the WHOLE set through a [`NativeWidgetPublisher`] whenever
//! anything in it changes. The SDK serves the daemon's `NativeWidgetSubscribe`
//! stream from it. A click or a wheel turn on an element with `on_click` /
//! `on_wheel` arrives at [`PluginCapability::native_widget_action`](crate::PluginCapability::native_widget_action);
//! the action `"flyout"` is Astra's own and opens the widget's `flyout` tree.
//!
//! Astra checks every tree (300 nodes, depth 24, 200 characters a text, 8
//! pictures of at most 512 px and 1 MiB — PNG, JPEG or WebP) and refuses
//! one that breaks a rule whole; the reason is written to the plugin's log.
//! Things that change with time alone need no new tree: [`clock`] shows the
//! time, a [`progress`] with a `per_second` rate runs on by itself, `pulse` and
//! `spin` loop.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::proto;

/// A number as the JSON carries it: the shortest decimal that reads back as the same `f32`
/// (`0.9`, not `0.8999999761581421`), so the three SDKs write one tree the same way. A number
/// that is not finite becomes `null`, which Astra refuses.
fn num(value: f32) -> Value {
    value
        .to_string()
        .parse::<f64>()
        .map_or(Value::Null, Value::from)
}

/// A fraction as a percentage, to four decimals and with no trailing zeros (`0.3` → `30%`).
fn percent(fraction: f32) -> String {
    let p = (f64::from(fraction) * 1_000_000.0).round() / 10_000.0;
    format!("{p}%")
}

/// The tree format version Astra reads.
pub const VERSION: u32 = 1;

/// Astra's own action: opens the widget's `flyout` tree above it.
pub const FLYOUT: &str = "flyout";

// ── Values ──────────────────────────────────────────────────────────────────

/// A length: pixels, a fraction of the parent (`relative(0.5)`, `"50%"`), `full` or `auto`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Px(f32),
    Fraction(f32),
    Auto,
}

impl From<f32> for Length {
    fn from(px: f32) -> Self {
        Length::Px(px)
    }
}

impl From<i32> for Length {
    fn from(px: i32) -> Self {
        Length::Px(px as f32)
    }
}

/// A fraction of the parent's size: `relative(1.0)` is all of it.
pub fn relative(fraction: f32) -> Length {
    Length::Fraction(fraction)
}

/// As much as the content needs.
pub fn auto() -> Length {
    Length::Auto
}

impl Length {
    fn json(self) -> Value {
        match self {
            Length::Px(px) => num(px),
            Length::Fraction(f) if f >= 1.0 => json!("full"),
            Length::Fraction(f) => json!(percent(f)),
            Length::Auto => json!("auto"),
        }
    }
}

/// A fill: a colour (`"#rrggbb"`, `"#rrggbbaa"`, `"#rgb"`, or one of Astra's own
/// that follow its theme: `"ink"`, `"ink_muted"`, `"bg"`, `"hairline"`, `"track"`,
/// `"success"`, `"warning"`, `"danger"`, `"info"`), or a [`linear_gradient`].
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    Color(String),
    Gradient {
        angle: f32,
        from: String,
        to: String,
    },
}

impl From<&str> for Paint {
    fn from(color: &str) -> Self {
        Paint::Color(color.to_string())
    }
}

impl From<String> for Paint {
    fn from(color: String) -> Self {
        Paint::Color(color)
    }
}

/// A linear gradient at `angle` degrees, as CSS reads it (0 = towards the top,
/// 90 = towards the right), from one colour to another.
pub fn linear_gradient(angle: f32, from: impl Into<String>, to: impl Into<String>) -> Paint {
    Paint::Gradient {
        angle,
        from: from.into(),
        to: to.into(),
    }
}

impl Paint {
    fn json(&self) -> Value {
        match self {
            Paint::Color(c) => json!(c),
            Paint::Gradient { angle, from, to } => {
                json!({ "angle": num(*angle), "from": from, "to": to })
            }
        }
    }
}

// ── Style ───────────────────────────────────────────────────────────────────

/// A look: what [`Styled`]'s calls set. Also the argument of `hover` / `active`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Style(Map<String, Value>);

impl Style {
    fn set(mut self, key: &str, value: Value) -> Self {
        self.0.insert(key.to_string(), value);
        self
    }

    fn json(&self) -> Option<Value> {
        (!self.0.is_empty()).then(|| Value::Object(self.0.clone()))
    }
}

/// GPUI's styling calls, on every element and on a [`Style`].
pub trait Styled: Sized {
    #[doc(hidden)]
    fn style_mut(&mut self) -> &mut Style;

    #[doc(hidden)]
    fn with(mut self, key: &str, value: Value) -> Self {
        let style = std::mem::take(self.style_mut());
        *self.style_mut() = style.set(key, value);
        self
    }

    // Layout.
    /// Lay the children out in a row. Without `flex`, `flex_row` or `flex_col` they
    /// stack as blocks, as in GPUI.
    fn flex(self) -> Self {
        self.with("direction", json!("row"))
    }
    fn flex_row(self) -> Self {
        self.with("direction", json!("row"))
    }
    fn flex_col(self) -> Self {
        self.with("direction", json!("col"))
    }
    fn flex_wrap(self) -> Self {
        self.with("wrap", json!(true))
    }
    fn items_start(self) -> Self {
        self.with("items", json!("start"))
    }
    fn items_center(self) -> Self {
        self.with("items", json!("center"))
    }
    fn items_end(self) -> Self {
        self.with("items", json!("end"))
    }
    fn items_stretch(self) -> Self {
        self.with("items", json!("stretch"))
    }
    fn justify_start(self) -> Self {
        self.with("justify", json!("start"))
    }
    fn justify_center(self) -> Self {
        self.with("justify", json!("center"))
    }
    fn justify_end(self) -> Self {
        self.with("justify", json!("end"))
    }
    fn justify_between(self) -> Self {
        self.with("justify", json!("between"))
    }
    fn justify_around(self) -> Self {
        self.with("justify", json!("around"))
    }
    fn gap(self, px: f32) -> Self {
        self.with("gap", num(px))
    }
    fn flex_1(self) -> Self {
        self.with("flex_1", json!(true))
    }
    fn flex_none(self) -> Self {
        self.with("flex_none", json!(true))
    }
    fn flex_grow(self) -> Self {
        self.with("flex_grow", json!(true))
    }
    fn flex_shrink_0(self) -> Self {
        self.with("flex_shrink_0", json!(true))
    }

    // Spacing.
    fn p(self, px: f32) -> Self {
        self.with("p", num(px))
    }
    fn px(self, px: f32) -> Self {
        self.with("px", num(px))
    }
    fn py(self, px: f32) -> Self {
        self.with("py", num(px))
    }
    fn pt(self, px: f32) -> Self {
        self.with("pt", num(px))
    }
    fn pr(self, px: f32) -> Self {
        self.with("pr", num(px))
    }
    fn pb(self, px: f32) -> Self {
        self.with("pb", num(px))
    }
    fn pl(self, px: f32) -> Self {
        self.with("pl", num(px))
    }
    fn mt(self, px: f32) -> Self {
        self.with("mt", num(px))
    }
    fn mr(self, px: f32) -> Self {
        self.with("mr", num(px))
    }
    fn mb(self, px: f32) -> Self {
        self.with("mb", num(px))
    }
    fn ml(self, px: f32) -> Self {
        self.with("ml", num(px))
    }

    // Size and place.
    fn w(self, length: impl Into<Length>) -> Self {
        self.with("w", length.into().json())
    }
    fn h(self, length: impl Into<Length>) -> Self {
        self.with("h", length.into().json())
    }
    /// Width and height at once.
    fn size(self, length: impl Into<Length>) -> Self {
        let length = length.into();
        self.w(length).h(length)
    }
    fn w_full(self) -> Self {
        self.w(relative(1.0))
    }
    fn h_full(self) -> Self {
        self.h(relative(1.0))
    }
    fn size_full(self) -> Self {
        self.size(relative(1.0))
    }
    fn min_w(self, length: impl Into<Length>) -> Self {
        self.with("min_w", length.into().json())
    }
    fn min_h(self, length: impl Into<Length>) -> Self {
        self.with("min_h", length.into().json())
    }
    fn max_w(self, length: impl Into<Length>) -> Self {
        self.with("max_w", length.into().json())
    }
    fn max_h(self, length: impl Into<Length>) -> Self {
        self.with("max_h", length.into().json())
    }
    fn relative(self) -> Self {
        self.with("position", json!("relative"))
    }
    /// Out of the flow, placed by `top` / `right` / `bottom` / `left` in its parent.
    fn absolute(self) -> Self {
        self.with("position", json!("absolute"))
    }
    fn top(self, length: impl Into<Length>) -> Self {
        self.with("top", length.into().json())
    }
    fn right(self, length: impl Into<Length>) -> Self {
        self.with("right", length.into().json())
    }
    fn bottom(self, length: impl Into<Length>) -> Self {
        self.with("bottom", length.into().json())
    }
    fn left(self, length: impl Into<Length>) -> Self {
        self.with("left", length.into().json())
    }

    // Surface.
    fn rounded(self, px: f32) -> Self {
        self.with("rounded", num(px))
    }
    /// Round ends, however big the element is.
    fn rounded_full(self) -> Self {
        self.rounded(999.0)
    }
    fn bg(self, paint: impl Into<Paint>) -> Self {
        self.with("bg", paint.into().json())
    }
    fn border(self, px: f32) -> Self {
        self.with("border", num(px))
    }
    fn border_color(self, color: impl Into<String>) -> Self {
        self.with("border_color", json!(color.into()))
    }
    fn opacity(self, opacity: f32) -> Self {
        self.with("opacity", num(opacity))
    }
    fn shadow_sm(self) -> Self {
        self.with("shadow", json!("sm"))
    }
    fn shadow_md(self) -> Self {
        self.with("shadow", json!("md"))
    }
    fn shadow_lg(self) -> Self {
        self.with("shadow", json!("lg"))
    }
    fn overflow_hidden(self) -> Self {
        self.with("overflow_hidden", json!(true))
    }

    // Text.
    fn text_size(self, px: f32) -> Self {
        self.with("text_size", num(px))
    }
    fn line_height(self, px: f32) -> Self {
        self.with("line_height", num(px))
    }
    fn text_color(self, color: impl Into<String>) -> Self {
        self.with("text_color", json!(color.into()))
    }
    /// 100–900; 400 is regular, 600 semibold.
    fn font_weight(self, weight: u16) -> Self {
        self.with("font_weight", json!(weight))
    }
    fn font_mono(self) -> Self {
        self.with("font", json!("mono"))
    }
    fn italic(self) -> Self {
        self.with("italic", json!(true))
    }
    fn text_left(self) -> Self {
        self.with("text_align", json!("left"))
    }
    fn text_center(self) -> Self {
        self.with("text_align", json!("center"))
    }
    fn text_right(self) -> Self {
        self.with("text_align", json!("right"))
    }
    /// One line, cut with an ellipsis.
    fn truncate(self) -> Self {
        self.with("truncate", json!(true))
    }
    /// At most `lines` lines, the last cut with an ellipsis.
    fn line_clamp(self, lines: u8) -> Self {
        self.with("line_clamp", json!(lines))
    }
}

impl Styled for Style {
    fn style_mut(&mut self) -> &mut Style {
        self
    }
}

// ── Elements ────────────────────────────────────────────────────────────────

/// Any element of a tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Node(Value);

macro_rules! element {
    ($name:ident) => {
        impl Styled for $name {
            fn style_mut(&mut self) -> &mut Style {
                &mut self.style
            }
        }
        impl From<$name> for Node {
            fn from(element: $name) -> Node {
                element.node()
            }
        }
        impl $name {
            /// A name that stays with this element from one tree to the next.
            pub fn key(mut self, key: impl Into<String>) -> Self {
                self.key = Some(key.into());
                self
            }
        }
    };
}

fn base(kind: &str, key: &Option<String>, style: &Style) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("type".into(), json!(kind));
    if let Some(key) = key {
        map.insert("key".into(), json!(key));
    }
    if let Some(style) = style.json() {
        map.insert("style".into(), style);
    }
    map
}

/// A box: its children in a row with `flex`, in a column with `flex_col`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Div {
    key: Option<String>,
    style: Style,
    hover: Option<Style>,
    active: Option<Style>,
    on_click: Option<String>,
    on_wheel: Option<String>,
    pulse: Option<u32>,
    children: Vec<Node>,
}

pub fn div() -> Div {
    Div::default()
}

impl Div {
    pub fn child(mut self, child: impl Into<Node>) -> Self {
        self.children.push(child.into());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = impl Into<Node>>) -> Self {
        self.children.extend(children.into_iter().map(Into::into));
        self
    }

    /// The look under the pointer: `.hover(|s| s.bg("#ffffff1a"))`.
    pub fn hover(mut self, look: impl FnOnce(Style) -> Style) -> Self {
        self.hover = Some(look(Style::default()));
        self
    }

    /// The look while pressed.
    pub fn active(mut self, look: impl FnOnce(Style) -> Style) -> Self {
        self.active = Some(look(Style::default()));
        self
    }

    /// A click sends `action` to the plugin ([`FLYOUT`] opens the flyout instead).
    pub fn on_click(mut self, action: impl Into<String>) -> Self {
        self.on_click = Some(action.into());
        self
    }

    /// A turn of the wheel sends `action` with a value: +1 a notch up, -1 a notch down.
    pub fn on_wheel(mut self, action: impl Into<String>) -> Self {
        self.on_wheel = Some(action.into());
        self
    }

    /// Fades in and out every `ms` milliseconds (200–20000).
    pub fn pulse(mut self, ms: u32) -> Self {
        self.pulse = Some(ms);
        self
    }

    fn node(self) -> Node {
        let mut map = base("div", &self.key, &self.style);
        if let Some(look) = self.hover.and_then(|s| s.json()) {
            map.insert("hover".into(), look);
        }
        if let Some(look) = self.active.and_then(|s| s.json()) {
            map.insert("active".into(), look);
        }
        if let Some(action) = self.on_click {
            map.insert("on_click".into(), json!(action));
        }
        if let Some(action) = self.on_wheel {
            map.insert("on_wheel".into(), json!(action));
        }
        if let Some(ms) = self.pulse {
            map.insert("pulse".into(), json!(ms));
        }
        if !self.children.is_empty() {
            map.insert(
                "children".into(),
                Value::Array(self.children.into_iter().map(|c| c.0).collect()),
            );
        }
        Node(Value::Object(map))
    }
}
element!(Div);

/// A line (or a few) of text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Text {
    key: Option<String>,
    text: String,
    style: Style,
    pulse: Option<u32>,
}

pub fn text(text: impl Into<String>) -> Text {
    Text {
        text: text.into(),
        ..Default::default()
    }
}

impl Text {
    pub fn pulse(mut self, ms: u32) -> Self {
        self.pulse = Some(ms);
        self
    }

    fn node(self) -> Node {
        let mut map = base("text", &self.key, &self.style);
        map.insert("text".into(), json!(self.text));
        if let Some(ms) = self.pulse {
            map.insert("pulse".into(), json!(ms));
        }
        Node(Value::Object(map))
    }
}
element!(Text);

/// A picture the widget sends with itself ([`Widget::image`]), by its name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Img {
    key: Option<String>,
    src: String,
    fit: Option<&'static str>,
    style: Style,
    pulse: Option<u32>,
}

pub fn img(src: impl Into<String>) -> Img {
    Img {
        src: src.into(),
        ..Default::default()
    }
}

impl Img {
    /// Fill the box, cropping (the default).
    pub fn object_cover(mut self) -> Self {
        self.fit = Some("cover");
        self
    }
    /// All of it inside the box.
    pub fn object_contain(mut self) -> Self {
        self.fit = Some("contain");
        self
    }
    /// Stretched to the box.
    pub fn object_fill(mut self) -> Self {
        self.fit = Some("fill");
        self
    }
    pub fn pulse(mut self, ms: u32) -> Self {
        self.pulse = Some(ms);
        self
    }

    fn node(self) -> Node {
        let mut map = base("img", &self.key, &self.style);
        map.insert("src".into(), json!(self.src));
        if let Some(fit) = self.fit {
            map.insert("fit".into(), json!(fit));
        }
        if let Some(ms) = self.pulse {
            map.insert("pulse".into(), json!(ms));
        }
        Node(Value::Object(map))
    }
}
element!(Img);

/// One of Astra's icons by name (`"media-play"`, `"media-pause"`, `"music"`, `"droplet"`…),
/// coloured by `text_color` and sized by `size`. A name this Astra does not have draws its room,
/// empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Icon {
    key: Option<String>,
    name: String,
    style: Style,
    spin: Option<u32>,
    pulse: Option<u32>,
}

pub fn icon(name: impl Into<String>) -> Icon {
    Icon {
        name: name.into(),
        ..Default::default()
    }
}

impl Icon {
    /// One turn every `ms` milliseconds (200–20000).
    pub fn spin(mut self, ms: u32) -> Self {
        self.spin = Some(ms);
        self
    }
    pub fn pulse(mut self, ms: u32) -> Self {
        self.pulse = Some(ms);
        self
    }

    fn node(self) -> Node {
        let mut map = base("icon", &self.key, &self.style);
        map.insert("name".into(), json!(self.name));
        if let Some(ms) = self.spin {
            map.insert("spin".into(), json!(ms));
        }
        if let Some(ms) = self.pulse {
            map.insert("pulse".into(), json!(ms));
        }
        Node(Value::Object(map))
    }
}
element!(Icon);

/// Shapes drawn from SVG path data (`M L H V C Q A Z`, absolute and relative), in the
/// canvas's own pixels: rings, curves, bars, sparklines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Canvas {
    key: Option<String>,
    style: Style,
    paths: Vec<Value>,
}

pub fn canvas() -> Canvas {
    Canvas::default()
}

impl Canvas {
    /// `d` filled with `paint`.
    pub fn fill(mut self, d: impl Into<String>, paint: impl Into<Paint>) -> Self {
        self.paths
            .push(json!({ "d": d.into(), "color": paint.into().json() }));
        self
    }

    /// `d` stroked `width` px wide with `paint`.
    pub fn stroke(mut self, d: impl Into<String>, width: f32, paint: impl Into<Paint>) -> Self {
        self.paths
            .push(json!({ "d": d.into(), "stroke": num(width), "color": paint.into().json() }));
        self
    }

    /// `d` stroked in dashes: `dash` is on, off, on, off… in px (at most 8 values).
    pub fn dashed(
        mut self,
        d: impl Into<String>,
        width: f32,
        paint: impl Into<Paint>,
        dash: impl IntoIterator<Item = f32>,
    ) -> Self {
        let dash: Vec<Value> = dash.into_iter().map(num).collect();
        self.paths.push(
            json!({ "d": d.into(), "stroke": num(width), "color": paint.into().json(), "dash": dash }),
        );
        self
    }

    fn node(self) -> Node {
        let mut map = base("canvas", &self.key, &self.style);
        map.insert("paths".into(), Value::Array(self.paths));
        Node(Value::Object(map))
    }
}
element!(Canvas);

/// A bar filled to `value` (0–1). With `per_second`, Astra runs it on by itself
/// (a timer, a track's position) until the next tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    key: Option<String>,
    value: f32,
    per_second: f32,
    fill: Paint,
    style: Style,
}

pub fn progress(value: f32) -> Progress {
    Progress {
        key: None,
        value,
        per_second: 0.0,
        fill: "ink".into(),
        style: Style::default(),
    }
}

impl Progress {
    /// How much of the bar a second adds (negative counts down), -10 to 10.
    pub fn per_second(mut self, rate: f32) -> Self {
        self.per_second = rate;
        self
    }
    /// The filled part's paint (the bar's own `bg` is its track).
    pub fn fill(mut self, paint: impl Into<Paint>) -> Self {
        self.fill = paint.into();
        self
    }

    fn node(self) -> Node {
        let mut map = base("progress", &self.key, &self.style);
        map.insert("value".into(), num(self.value));
        if self.per_second != 0.0 {
            map.insert("per_second".into(), num(self.per_second));
        }
        map.insert("fill".into(), self.fill.json());
        Node(Value::Object(map))
    }
}
element!(Progress);

impl Default for Progress {
    fn default() -> Self {
        progress(0.0)
    }
}

/// The time now in `format` (strftime: `"%H:%M"`, `"%a %d"`), kept current by Astra.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Clock {
    key: Option<String>,
    format: String,
    style: Style,
}

pub fn clock(format: impl Into<String>) -> Clock {
    Clock {
        format: format.into(),
        ..Default::default()
    }
}

impl Clock {
    fn node(self) -> Node {
        let mut map = base("clock", &self.key, &self.style);
        map.insert("format".into(), json!(self.format));
        Node(Value::Object(map))
    }
}
element!(Clock);

// ── A widget and its set ────────────────────────────────────────────────────

/// One widget: a tree for each format it draws, and the pictures they name.
/// The `id` and the formats are the ones its `[[native_widgets]]` entry lists.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Widget {
    id: String,
    trees: BTreeMap<&'static str, Node>,
    images: HashMap<String, Vec<u8>>,
}

impl Widget {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Default::default()
        }
    }

    /// 48 × 48 on the taskbar.
    pub fn bar_s(self, tree: impl Into<Node>) -> Self {
        self.tree("bar.s", tree)
    }
    /// 120 × 48 on the taskbar.
    pub fn bar_m(self, tree: impl Into<Node>) -> Self {
        self.tree("bar.m", tree)
    }
    /// 240 × 48 on the taskbar.
    pub fn bar_l(self, tree: impl Into<Node>) -> Self {
        self.tree("bar.l", tree)
    }
    /// 124 × 128 on the island's Home: 2 × 2 of its cells.
    pub fn island_s(self, tree: impl Into<Node>) -> Self {
        self.tree("island.s", tree)
    }
    /// 256 × 128 on the island's Home: 4 × 2 of its cells.
    pub fn island_m(self, tree: impl Into<Node>) -> Self {
        self.tree("island.m", tree)
    }
    /// 256 × 264 on the island's Home: 4 × 4 of its cells.
    pub fn island_l(self, tree: impl Into<Node>) -> Self {
        self.tree("island.l", tree)
    }
    /// 320 wide, opened above the widget on the bar (beside it on the island) by the action
    /// [`FLYOUT`]; its root's `h` (80–480) is its height.
    pub fn flyout(self, tree: impl Into<Node>) -> Self {
        self.tree("flyout", tree)
    }

    fn tree(mut self, format: &'static str, tree: impl Into<Node>) -> Self {
        self.trees.insert(format, tree.into());
        self
    }

    /// A picture an `img(name)` shows: PNG, JPEG or WebP bytes, at most 512 px a side.
    pub fn image(mut self, name: impl Into<String>, bytes: impl Into<Vec<u8>>) -> Self {
        self.images.insert(name.into(), bytes.into());
        self
    }

    /// The trees as Astra reads them.
    pub fn tree_json(&self) -> String {
        let trees: Map<String, Value> = self
            .trees
            .iter()
            .map(|(f, n)| (f.to_string(), n.0.clone()))
            .collect();
        json!({ "v": VERSION, "trees": trees }).to_string()
    }
}

impl From<Widget> for proto::PluginNativeWidget {
    fn from(widget: Widget) -> Self {
        proto::PluginNativeWidget {
            tree_json: widget.tree_json(),
            id: widget.id,
            images: widget.images,
        }
    }
}

/// A click or a wheel turn on a widget.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetAction {
    pub widget_id: String,
    /// The `on_click` / `on_wheel` name.
    pub action: String,
    /// A wheel turn's notches (+ up, - down); `None` for a click.
    pub value: Option<f64>,
}

impl From<proto::PluginNativeWidgetAction> for WidgetAction {
    fn from(a: proto::PluginNativeWidgetAction) -> Self {
        Self {
            widget_id: a.widget_id,
            action: a.action,
            value: a.value,
        }
    }
}

/// What the plugin draws now, served as the `NativeWidgetSubscribe` stream.
/// Cheap to clone; every clone publishes to the same subscriber.
#[derive(Clone)]
pub struct NativeWidgetPublisher {
    tx: Arc<tokio::sync::watch::Sender<proto::PluginNativeWidgets>>,
}

impl Default for NativeWidgetPublisher {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeWidgetPublisher {
    pub fn new() -> Self {
        Self {
            tx: Arc::new(tokio::sync::watch::channel(proto::PluginNativeWidgets::default()).0),
        }
    }

    /// Replace every widget's trees. A widget left out shows nothing until it is
    /// sent again. Publishing faster than about ten times a second is fine: Astra
    /// reads the latest.
    pub fn publish(&self, widgets: impl IntoIterator<Item = Widget>) {
        let set = proto::PluginNativeWidgets {
            widgets: widgets.into_iter().map(Into::into).collect(),
        };
        self.tx.send_replace(set);
    }

    /// The latest set, as Astra will receive it.
    pub fn latest(&self) -> proto::PluginNativeWidgets {
        self.tx.borrow().clone()
    }

    /// The latest set now, then on every publish.
    pub fn stream(
        &self,
    ) -> impl tokio_stream::Stream<Item = proto::PluginNativeWidgets> + Send + 'static {
        let mut rx = self.tx.subscribe();
        async_stream::stream! {
            let first = rx.borrow_and_update().clone();
            yield first;
            while rx.changed().await.is_ok() {
                let latest = rx.borrow_and_update().clone();
                yield latest;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_stream::StreamExt;

    #[test]
    fn a_tree_is_the_json_astra_reads() {
        let bar = div()
            .flex()
            .items_center()
            .gap(8.0)
            .px(12.0)
            .w_full()
            .bg(linear_gradient(120.0, "#ff7a59", "#f2416b"))
            .hover(|s| s.opacity(0.9))
            .on_click("toggle")
            .child(
                canvas()
                    .size(28.0)
                    .stroke("M14 2 A12 12 0 1 1 13.9 2", 3.0, "#ffffff")
                    .dashed("M0 27 L28 27", 1.0, "ink_muted", [2.0, 2.0]),
            )
            .child(text("16:05").text_size(15.0).font_weight(600).truncate())
            .child(
                progress(0.4)
                    .per_second(0.01)
                    .fill("success")
                    .h(3.0)
                    .w(relative(0.5)),
            )
            .child(clock("%H:%M"))
            .child(icon("media-pause").spin(1200))
            .child(img("art").object_contain().key("cover"));
        let widget = Widget::new("timer")
            .bar_m(bar)
            .image("art", vec![0x89, b'P']);
        let tree: Value = serde_json::from_str(&widget.tree_json()).unwrap();
        let root = &tree["trees"]["bar.m"];
        assert_eq!(tree["v"], 1);
        assert_eq!(root["type"], "div");
        assert_eq!(root["style"]["direction"], "row");
        assert_eq!(root["style"]["w"], "full");
        assert_eq!(root["style"]["bg"]["angle"], 120.0);
        assert_eq!(root["hover"]["opacity"], 0.9);
        assert_eq!(root["on_click"], "toggle");
        let children = root["children"].as_array().unwrap();
        assert_eq!(children[0]["paths"][1]["dash"][0], 2.0);
        assert_eq!(children[1]["style"]["truncate"], true);
        assert_eq!(children[2]["style"]["w"], "50%");
        assert_eq!(children[2]["fill"], "success");
        assert_eq!(children[3]["format"], "%H:%M");
        assert_eq!(children[4]["spin"], 1200);
        assert_eq!(children[5]["fit"], "contain");
        assert_eq!(children[5]["key"], "cover");
        let wire: proto::PluginNativeWidget = widget.into();
        assert_eq!(wire.id, "timer");
        assert_eq!(wire.images["art"], vec![0x89, b'P']);
    }

    /// One widget that uses every element and most of the look.
    fn kitchen_sink() -> Widget {
        let bar = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(8.0)
            .px(12.0)
            .py(4.0)
            .size_full()
            .rounded(10.0)
            .bg(linear_gradient(120.0, "#ff7a59", "#f2416b"))
            .border(1.0)
            .border_color("#ffffff33")
            .shadow_md()
            .overflow_hidden()
            .opacity(0.95)
            .hover(|s| s.opacity(0.9))
            .active(|s| s.opacity(0.8))
            .on_click("toggle")
            .on_wheel("volume")
            .key("root")
            .child(icon("play").size(16.0).text_color("#ffffff").spin(1200))
            .child(
                div()
                    .flex_col()
                    .flex_1()
                    .min_w(0.0)
                    .child(
                        text("Focus")
                            .text_size(13.0)
                            .font_weight(600)
                            .line_height(16.0)
                            .truncate()
                            .text_color("info"),
                    )
                    .child(
                        text("25 minutes left")
                            .text_size(11.0)
                            .italic()
                            .line_clamp(2)
                            .text_color("ink_muted")
                            .pulse(900),
                    )
                    .child(
                        progress(0.3)
                            .per_second(-0.001)
                            .fill("success")
                            .bg("#ffffff40")
                            .h(3.0)
                            .w(relative(0.5))
                            .rounded_full(),
                    ),
            )
            .child(
                img("art")
                    .object_cover()
                    .size(28.0)
                    .rounded(6.0)
                    .key("cover"),
            )
            .child(
                canvas()
                    .size(28.0)
                    .fill("M0 0 L28 0 L28 28 Z", "info")
                    .stroke("M14 2 A12 12 0 1 1 13.9 2", 3.0, "#ffffff")
                    .dashed("M0 27 L28 27", 1.0, "ink_muted", [2.0, 2.0]),
            )
            .child(clock("%H:%M").font_mono().text_right());
        let flyout = div()
            .flex_col()
            .gap(12.0)
            .p(16.0)
            .h(160.0)
            .relative()
            .child(
                text("Focus timer")
                    .text_size(16.0)
                    .font_weight(600)
                    .text_center(),
            )
            .child(div().absolute().top(8.0).right(8.0).child(icon("x")));
        Widget::new("timer")
            .bar_m(bar)
            .flyout(flyout)
            .image("art", vec![0x89, b'P', b'N', b'G'])
    }

    /// Every SDK writes one widget the same way: `testdata/native-widget/kitchen-sink.json` is
    /// what this builder writes, the Python and TypeScript SDKs' tests build the same widget
    /// and compare, and Astra's reader takes it. `ASTRA_BLESS=1` rewrites the file from here.
    #[test]
    fn every_sdk_writes_the_kitchen_sink_the_same() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../testdata/native-widget/kitchen-sink.json");
        let built: Value = serde_json::from_str(&kitchen_sink().tree_json()).unwrap();
        if std::env::var_os("ASTRA_BLESS").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, serde_json::to_string_pretty(&built).unwrap() + "\n").unwrap();
        }
        let golden: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(built, golden, "{}", path.display());
        assert_eq!(built["trees"]["bar.m"]["hover"]["opacity"], json!(0.9));
        assert_eq!(
            built["trees"]["bar.m"]["children"][1]["children"][2]["style"]["w"],
            "50%"
        );
    }

    #[test]
    fn an_empty_look_is_left_out() {
        let tree: Value = serde_json::from_str(&Widget::new("w").bar_s(div()).tree_json()).unwrap();
        assert_eq!(tree["trees"]["bar.s"], json!({ "type": "div" }));
    }

    #[tokio::test]
    async fn the_stream_serves_the_latest_now_and_on_every_publish() {
        let publisher = NativeWidgetPublisher::new();
        let mut stream = Box::pin(publisher.stream());
        assert!(stream.next().await.unwrap().widgets.is_empty());
        publisher.publish([Widget::new("a").bar_s(text("1"))]);
        assert_eq!(stream.next().await.unwrap().widgets[0].id, "a");
        assert_eq!(publisher.latest().widgets.len(), 1);
    }
}
