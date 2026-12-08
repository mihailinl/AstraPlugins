// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

//! Focus Timer — a 25-minute focus timer on Astra's taskbar.
//!
//! The Rust example of `native_widgets`. The plugin draws nothing itself: it
//! sends a TREE — GPUI's building blocks (boxes, a canvas, an icon, two texts)
//! as data — and Astra draws it on the bar. Every change is the whole set again
//! through one `NativeWidgetPublisher`; a click (`on_click("toggle")`) or a
//! wheel turn (`on_wheel("adjust")`) comes back to `native_widget_action`.
//!
//! The ring and the time left are this plugin's numbers, and a tree moves only
//! when a new one is sent, so while the timer runs a task sends the widget once
//! a second. While it is paused nothing is sent at all.
//!
//! Two impl blocks, as in `dice-roller`: the plain one holds helpers the macro
//! never sees, the `#[astra::plugin]` one holds what Astra calls.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use astra_plugin_sdk::native_widget::{Div, Styled, canvas, div, icon, linear_gradient, text};
use astra_plugin_sdk::prelude::*;

/// One focus session, and what the ring's whole turn stands for.
const FOCUS: Duration = Duration::from_secs(25 * 60);
/// The most the wheel sets: the time left still reads as `mm:ss`.
const MOST: Duration = Duration::from_secs(99 * 60);
/// The widget's id, as `[[native_widgets]]` in plugin.toml lists it.
const WIDGET: &str = "focus";
/// The ring's track: a whole circle of radius 13 in the 32 × 32 canvas, from its top.
const RING: &str = "M16 3 A13 13 0 1 1 15.99 3";

/// The timer: what was left when it was last started or paused, and since when it runs.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Timer {
    left: Duration,
    since: Option<Instant>,
    /// Wheel turns short of a whole notch: a touchpad sends fractions of one.
    wheel: f64,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            left: FOCUS,
            since: None,
            wheel: 0.0,
        }
    }
}

impl Timer {
    fn running(&self) -> bool {
        self.since.is_some()
    }

    /// The time left at `now`.
    fn left_at(&self, now: Instant) -> Duration {
        match self.since {
            Some(since) => self
                .left
                .saturating_sub(now.saturating_duration_since(since)),
            None => self.left,
        }
    }

    /// Start, or pause. A finished timer starts again from 25 minutes.
    fn toggle(&mut self, now: Instant) {
        if self.running() {
            self.left = self.left_at(now);
            self.since = None;
        } else {
            if self.left.is_zero() {
                self.left = FOCUS;
            }
            self.since = Some(now);
        }
    }

    /// A run that has reached zero stops there.
    fn settle(&mut self, now: Instant) {
        if self.running() && self.left_at(now).is_zero() {
            self.left = Duration::ZERO;
            self.since = None;
        }
    }

    /// A wheel turn while paused: a minute a notch, up adds. Whether the time changed.
    fn adjust(&mut self, notches: f64) -> bool {
        if self.running() || !notches.is_finite() {
            return false;
        }
        self.wheel += notches;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        if whole == 0.0 {
            return false;
        }
        let before = self.left;
        let secs = (self.left.as_secs_f64() + whole * 60.0).clamp(0.0, MOST.as_secs_f64());
        self.left = Duration::from_secs_f64(secs);
        self.left != before
    }
}

/// `mm:ss`, counting a started second as a whole one, as a countdown does.
fn mm_ss(left: Duration) -> String {
    let secs = left.as_millis().div_ceil(1000);
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// The point `share` (0–1) of a circle's turn from its top, clockwise.
fn on_circle(cx: f32, cy: f32, r: f32, share: f32) -> (f32, f32) {
    let a = share * std::f32::consts::TAU;
    (cx + r * a.sin(), cy - r * a.cos())
}

/// The lit part of the ring for `share` (0–1) of the time left; none when nothing is
/// left. Close to a whole turn it is the whole ring: an arc whose two ends round to
/// the same point draws nothing.
fn arc(share: f32) -> Option<String> {
    if share.is_nan() || share <= 0.0005 {
        return None;
    }
    if share >= 0.9995 {
        return Some(RING.to_string());
    }
    let (x, y) = on_circle(16.0, 16.0, 13.0, share);
    Some(format!(
        "M16 3 A13 13 0 {} 1 {x:.2} {y:.2}",
        u8::from(share > 0.5)
    ))
}

/// The ring of a dial `d` px across, its line `line` px wide: the whole track and the
/// lit arc for `share` of the time left (none when nothing is left), as `arc` draws the
/// bar's 32 px ring.
fn dial_paths(d: f32, line: f32, share: f32) -> (String, Option<String>) {
    let c = d / 2.0;
    let r = c - line / 2.0 - 0.5;
    let top = c - r;
    let track = format!("M{c} {top} A{r} {r} 0 1 1 {:.2} {top}", c - 0.01);
    if share.is_nan() || share <= 0.0005 {
        return (track, None);
    }
    if share >= 0.9995 {
        return (track.clone(), Some(track));
    }
    let (x, y) = on_circle(c, c, r, share);
    let lit = format!(
        "M{c} {top} A{r} {r} 0 {} 1 {x:.2} {y:.2}",
        u8::from(share > 0.5)
    );
    (track, Some(lit))
}

/// The island's dial: the ring with the time left in its middle.
fn dial(d: f32, line: f32, size: f32, left: Duration, share: f32) -> Div {
    let (track, lit) = dial_paths(d, line, share);
    let mut ring = canvas().w(d).h(d).stroke(track, line, "#ffffff40");
    if let Some(lit) = lit {
        ring = ring.stroke(lit, line, "#ffffff");
    }
    div().relative().w(d).h(d).flex_none().child(ring).child(
        div()
            .absolute()
            .top(0.0)
            .left(0.0)
            .w(d)
            .h(d)
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                text(mm_ss(left))
                    .text_size(size)
                    .line_height(size + 4.0)
                    .font_weight(600)
                    .text_color("#ffffff"),
            ),
    )
}

/// The widget at `now`: the approved design, with the timer's state in it.
fn draw(timer: &Timer, now: Instant) -> Widget {
    let left = timer.left_at(now);
    let share = left.as_secs_f32() / FOCUS.as_secs_f32();
    let mut ring = canvas().w(32.0).h(32.0).stroke(RING, 3.0, "#ffffff40");
    if let Some(d) = arc(share) {
        ring = ring.stroke(d, 3.0, "#ffffff");
    }
    let glyph = if timer.running() {
        "media-pause"
    } else {
        "media-play"
    };
    let bar = div()
        .flex()
        .items_center()
        .gap(10.0)
        .pl(8.0)
        .pr(14.0)
        .w_full()
        .h_full()
        .bg(linear_gradient(120.0, "#ff7a59", "#f2416b"))
        .hover(|s| s.opacity(0.92))
        .active(|s| s.opacity(0.84))
        .on_click("toggle")
        .on_wheel("adjust")
        .child(
            div()
                .relative()
                .w(32.0)
                .h(32.0)
                .flex_none()
                .child(ring)
                .child(
                    icon(glyph)
                        .absolute()
                        .top(9.0)
                        .left(9.0)
                        .w(14.0)
                        .h(14.0)
                        .text_color("#ffffff"),
                ),
        )
        .child(
            div()
                .flex_col()
                .child(
                    text(mm_ss(left))
                        .text_size(17.0)
                        .line_height(20.0)
                        .font_weight(600)
                        .text_color("#ffffff"),
                )
                .child(
                    text("Focus")
                        .text_size(11.0)
                        .line_height(13.0)
                        .text_color("#ffe1d8"),
                ),
        );
    // The island's two sizes: a click starts or pauses, the wheel sets the time while paused,
    // as on the bar.
    let label = |size: f32, line: f32| {
        text("Focus")
            .text_size(size)
            .line_height(line)
            .font_weight(600)
            .text_color("#ffffff")
    };
    let small = div()
        .flex_col()
        .items_center()
        .gap(4.0)
        .p(10.0)
        .w_full()
        .h_full()
        .bg(linear_gradient(140.0, "#ff7a59", "#f2416b"))
        .hover(|s| s.opacity(0.94))
        .active(|s| s.opacity(0.86))
        .on_click("toggle")
        .on_wheel("adjust")
        .child(label(12.0, 14.0))
        .child(dial(84.0, 4.0, 18.0, left, share));
    let state = if timer.running() {
        "Running"
    } else if left.is_zero() {
        "Done"
    } else {
        "Paused"
    };
    let medium = div()
        .flex()
        .items_center()
        .gap(16.0)
        .pl(14.0)
        .pr(16.0)
        .w_full()
        .h_full()
        .bg(linear_gradient(120.0, "#ff7a59", "#f2416b"))
        .hover(|s| s.opacity(0.94))
        .active(|s| s.opacity(0.86))
        .on_click("toggle")
        .on_wheel("adjust")
        .child(dial(100.0, 5.0, 22.0, left, share))
        .child(
            div()
                .flex_col()
                .gap(6.0)
                .flex_1()
                .child(label(15.0, 18.0))
                .child(
                    text(state)
                        .text_size(12.0)
                        .line_height(14.0)
                        .text_color("#ffe1d8"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(4.0)
                        .mt(4.0)
                        .child(icon(glyph).w(12.0).h(12.0).text_color("#ffffff"))
                        .child(
                            text(if timer.running() { "Pause" } else { "Start" })
                                .text_size(12.0)
                                .text_color("#ffffff"),
                        ),
                ),
        );
    Widget::new(WIDGET)
        .bar_m(bar)
        .island_s(small)
        .island_m(medium)
}

/// The widget now if the timer runs (a run that has just reached zero is drawn stopped).
fn frame(timer: &Mutex<Timer>, now: Instant) -> Option<Widget> {
    let mut timer = timer.lock().unwrap_or_else(PoisonError::into_inner);
    if !timer.running() {
        return None;
    }
    timer.settle(now);
    Some(draw(&timer, now))
}

/// While the timer runs, the widget again every second, so the ring and the time move.
async fn tick(timer: Arc<Mutex<Timer>>, publisher: NativeWidgetPublisher) {
    let mut every = tokio::time::interval(Duration::from_secs(1));
    loop {
        every.tick().await;
        if let Some(widget) = frame(&timer, Instant::now()) {
            publisher.publish([widget]);
        }
    }
}

#[derive(Default)]
pub struct FocusTimer {
    timer: Arc<Mutex<Timer>>,
    widgets: OnceLock<NativeWidgetPublisher>,
}

// ── helpers: an ordinary inherent impl the macro never looks at ──────────────

impl FocusTimer {
    fn state(&self) -> MutexGuard<'_, Timer> {
        self.timer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The one publisher, made on first use: it holds the widget as it is, and
    /// starts the task that sends it every second while the timer runs.
    fn publisher(&self) -> NativeWidgetPublisher {
        self.widgets
            .get_or_init(|| {
                let publisher = NativeWidgetPublisher::new();
                publisher.publish([draw(&self.state(), Instant::now())]);
                // The SDK asks for the publisher from inside its runtime; outside
                // one (a unit test) there is no task to start.
                if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                    runtime.spawn(tick(self.timer.clone(), publisher.clone()));
                }
                publisher
            })
            .clone()
    }

    /// A click or a wheel turn on the widget; whether it changed.
    fn act(&self, action: &str, value: Option<f64>, now: Instant) -> bool {
        let mut timer = self.state();
        match action {
            "toggle" => {
                timer.toggle(now);
                true
            }
            "adjust" => timer.adjust(value.unwrap_or(0.0)),
            _ => false,
        }
    }
}

// ── what Astra calls ─────────────────────────────────────────────────────────

#[astra::plugin]
impl FocusTimer {
    /// The widget `[[native_widgets]]` in plugin.toml lists. The SDK serves
    /// Astra the latest set from this publisher, and every set after it.
    #[hook]
    fn native_widgets(&self) -> Option<NativeWidgetPublisher> {
        Some(self.publisher())
    }

    /// `toggle` (a click) starts or pauses the timer; `adjust` (the wheel, while
    /// paused) moves the time left a minute a notch. Then the widget is sent again.
    #[hook]
    async fn native_widget_action(
        &self,
        _ctx: &PluginContext,
        action: WidgetAction,
    ) -> anyhow::Result<()> {
        if action.widget_id != WIDGET {
            return Ok(());
        }
        let now = Instant::now();
        if self.act(&action.action, action.value, now) {
            let widget = draw(&self.state(), now);
            self.publisher().publish([widget]);
        }
        Ok(())
    }
}

astra::main!(FocusTimer::default());

#[cfg(test)]
mod tests {
    use super::*;
    use astra_plugin_sdk::prelude::serde_json::{self, Value};

    fn tree(timer: &Timer, now: Instant) -> Value {
        serde_json::from_str(&draw(timer, now).tree_json()).unwrap()
    }

    #[test]
    fn a_countdown_counts_a_started_second_as_whole() {
        assert_eq!(mm_ss(FOCUS), "25:00");
        assert_eq!(mm_ss(Duration::from_secs(965)), "16:05");
        assert_eq!(mm_ss(Duration::from_millis(964_200)), "16:05");
        assert_eq!(mm_ss(Duration::ZERO), "00:00");
        assert_eq!(mm_ss(MOST), "99:00");
    }

    #[test]
    fn the_arc_is_the_share_left_from_the_top_clockwise() {
        assert_eq!(arc(0.0), None);
        assert_eq!(arc(1.0).as_deref(), Some(RING));
        assert_eq!(arc(0.25).as_deref(), Some("M16 3 A13 13 0 0 1 29.00 16.00"));
        // More than half a turn takes the large arc.
        assert!(arc(0.64).unwrap().starts_with("M16 3 A13 13 0 1 1 "));
        // Just short of a whole turn is still the ring, not an arc whose ends meet.
        assert_eq!(arc(0.9999).as_deref(), Some(RING));
    }

    #[test]
    fn the_tree_is_the_approved_design() {
        let t0 = Instant::now();
        let mut timer = Timer::default();
        timer.toggle(t0);
        // 16:05 left — 0.64 of the ring, as the design was drawn.
        let tree = tree(&timer, t0 + (FOCUS - Duration::from_secs(965)));
        assert_eq!(tree["v"], 1);
        let formats: Vec<&String> = tree["trees"].as_object().unwrap().keys().collect();
        assert_eq!(
            formats,
            ["bar.m", "island.m", "island.s"],
            "the formats plugin.toml lists"
        );
        for island in ["island.s", "island.m"] {
            let root = &tree["trees"][island];
            assert_eq!(root["on_click"], "toggle", "{island}");
            assert_eq!(root["on_wheel"], "adjust", "{island}");
        }
        let root = &tree["trees"]["bar.m"];
        assert_eq!(root["on_click"], "toggle");
        assert_eq!(root["on_wheel"], "adjust");
        assert_eq!(root["style"]["bg"]["from"], "#ff7a59");
        assert_eq!(root["style"]["bg"]["to"], "#f2416b");
        let ring = &root["children"][0];
        assert_eq!(ring["children"][1]["name"], "media-pause");
        let paths = ring["children"][0]["paths"].as_array().unwrap();
        assert_eq!(paths.len(), 2, "the track and the time left");
        let (x, y) = on_circle(16.0, 16.0, 13.0, 965.0 / 1500.0);
        assert_eq!(paths[1]["d"], format!("M16 3 A13 13 0 1 1 {x:.2} {y:.2}"));
        let words = &root["children"][1]["children"];
        assert_eq!(words[0]["text"], "16:05");
        assert_eq!(words[1]["text"], "Focus");
    }

    #[test]
    fn a_click_starts_and_pauses_and_a_finished_run_starts_again() {
        let t0 = Instant::now();
        let mut timer = Timer::default();
        timer.toggle(t0);
        assert!(timer.running());
        let t1 = t0 + Duration::from_secs(60);
        assert_eq!(timer.left_at(t1), FOCUS - Duration::from_secs(60));
        timer.toggle(t1);
        assert!(!timer.running());
        assert_eq!(
            timer.left_at(t1 + Duration::from_secs(600)),
            FOCUS - Duration::from_secs(60),
            "paused, it keeps its time"
        );
        timer.toggle(t1);
        let end = t1 + FOCUS;
        timer.settle(end);
        assert!(!timer.running());
        assert_eq!(timer.left, Duration::ZERO);
        assert_eq!(
            tree(&timer, end)["trees"]["bar.m"]["children"][0]["children"][1]["name"],
            "media-play"
        );
        timer.toggle(end);
        assert!(timer.running());
        assert_eq!(timer.left_at(end), FOCUS);
    }

    #[test]
    fn the_wheel_moves_the_time_a_minute_a_notch_only_while_paused() {
        let mut timer = Timer::default();
        assert!(timer.adjust(2.0));
        assert_eq!(timer.left, FOCUS + Duration::from_secs(120));
        assert!(timer.adjust(-3.0));
        assert_eq!(timer.left, FOCUS - Duration::from_secs(60));
        // A touchpad's fractions add up to notches.
        assert!(!timer.adjust(0.5));
        assert!(timer.adjust(0.5));
        assert_eq!(timer.left, FOCUS);
        assert!(!timer.adjust(f64::NAN));
        assert!(timer.adjust(-1000.0));
        assert_eq!(timer.left, Duration::ZERO);
        assert!(timer.adjust(1000.0));
        assert_eq!(timer.left, MOST);
        timer.toggle(Instant::now());
        assert!(!timer.adjust(1.0), "running: the wheel does nothing");
    }

    #[test]
    fn every_state_stays_inside_astras_limits() {
        let t0 = Instant::now();
        let finished = Timer {
            left: Duration::ZERO,
            ..Timer::default()
        };
        let longest = Timer {
            left: MOST,
            since: Some(t0),
            wheel: 0.0,
        };
        for timer in [Timer::default(), finished, longest] {
            let json = draw(&timer, t0).tree_json();
            assert!(json.len() <= 64 * 1024, "a widget's trees: 64 KiB");
            let tree: Value = serde_json::from_str(&json).unwrap();
            let ring = &tree["trees"]["bar.m"]["children"][0];
            let paths = ring["children"][0]["paths"].as_array().unwrap();
            assert!(!paths.is_empty(), "a canvas draws 1 to 32 paths");
            for path in paths {
                assert!(path["d"].as_str().unwrap().len() <= 8 * 1024);
            }
        }
    }

    #[test]
    fn the_widget_is_the_one_the_manifest_lists() {
        let manifest = include_str!("../plugin.toml");
        assert!(manifest.contains(&format!("id = \"{WIDGET}\"")));
        assert!(manifest.contains("formats = [\"bar.m\", \"island.s\", \"island.m\"]"));
    }
}
