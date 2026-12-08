// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

/**
 * The `native_widgets` capability: widgets on Astra's taskbar and the island,
 * drawn by Astra with GPUI from the building blocks you send.
 *
 * A plugin declares `[capabilities] native_widgets = true` and lists its
 * widgets in `[[native_widgets]]` (an `id`, a `name`, the `formats` it draws).
 * It builds each widget's trees with GPUI's own names, in camelCase —
 *
 * ```typescript
 * import { div, icon, linearGradient, text, Widget } from "astra-plugin-sdk";
 *
 * const bar = div()
 *   .flex()
 *   .itemsCenter()
 *   .gap(8)
 *   .px(12)
 *   .bg(linearGradient(120, "#ff7a59", "#f2416b"))
 *   .child(icon("media-pause").size(16).textColor("#ffffff"))
 *   .child(text("16:05").textSize(15).fontWeight(600).textColor("#ffffff"))
 *   .onClick("toggle");
 * const timer = new Widget("timer").barM(bar);
 * ```
 *
 * — and publishes the WHOLE set through `this.nativeWidgets` (a
 * {@link NativeWidgetPublisher}) whenever anything in it changes. The SDK
 * serves the daemon's `NativeWidgetSubscribe` stream from it. A click or a
 * wheel turn on an element with `onClick` / `onWheel` arrives at
 * `Plugin.nativeWidgetAction`; the action {@link FLYOUT} is Astra's own and
 * opens the widget's `flyout` tree.
 *
 * Astra checks every tree (300 nodes, depth 24, 200 characters a text, 8
 * pictures of at most 512 px and 1 MiB — PNG, JPEG or WebP) and refuses
 * one that breaks a rule whole; the reason is written to the plugin's log.
 * Things that change with time alone need no new tree: {@link clock} shows the
 * time, a {@link progress} with a `perSecond` rate runs on by itself, `pulse`
 * and `spin` loop.
 *
 * The builders change the element they are called on and return it. An
 * element is copied into its parent by `child()` and into the widget by
 * `barM()` and the rest, so changing it afterwards changes nothing already
 * built.
 */

/** A JSON value, as a tree carries it. */
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

/** One element of a tree, as Astra reads it. */
export type NodeJson = { [key: string]: Json };

/** The tree format version Astra reads. */
export const VERSION = 1;

/** Astra's own action: opens the widget's `flyout` tree above it. */
export const FLYOUT = "flyout";

/** A number as the JSON carries it. One that is not finite becomes `null`, which Astra refuses. */
function num(value: number): number | null {
  return Number.isFinite(value) ? value : null;
}

/** A whole number (a weight, a line count, milliseconds). */
function int(value: number): number | null {
  return Number.isFinite(value) ? Math.trunc(value) : null;
}

/** A fraction as a percentage, to four decimals and with no trailing zeros (`0.3` → `30%`). */
function percent(fraction: number): string {
  // Half away from zero, as Rust's `round` — `Math.round` alone rounds -x.5 up.
  const scaled = fraction * 1_000_000;
  const p = (Math.sign(scaled) * Math.round(Math.abs(scaled))) / 10_000;
  return `${p}%`;
}

// ── Values ──────────────────────────────────────────────────────────────────

/** A fraction of the parent's size — what {@link relative} makes. */
export interface Relative {
  readonly relative: number;
}

/** A length: pixels, a fraction of the parent ({@link relative}) or {@link auto}. */
export type Length = number | Relative | "auto";

/** A fraction of the parent's size: `relative(1)` is all of it. */
export function relative(fraction: number): Relative {
  return { relative: fraction };
}

/** As much as the content needs. */
export function auto(): "auto" {
  return "auto";
}

function lengthJson(length: Length): Json {
  if (typeof length === "number") return num(length);
  if (length === "auto") return "auto";
  return length.relative >= 1 ? "full" : percent(length.relative);
}

/** A linear gradient — what {@link linearGradient} makes. */
export interface Gradient {
  readonly angle: number;
  readonly from: string;
  readonly to: string;
}

/**
 * A fill: a colour (`"#rrggbb"`, `"#rrggbbaa"`, `"#rgb"`, or one of Astra's own
 * that follow its theme: `"ink"`, `"ink_muted"`, `"bg"`, `"hairline"`,
 * `"track"`, `"success"`, `"warning"`, `"danger"`, `"info"`), or a
 * {@link linearGradient}.
 */
export type Paint = string | Gradient;

/**
 * A linear gradient at `angle` degrees, as CSS reads it (0 = towards the top,
 * 90 = towards the right), from one colour to another.
 */
export function linearGradient(angle: number, from: string, to: string): Gradient {
  return { angle, from, to };
}

function paintJson(paint: Paint): Json {
  return typeof paint === "string" ? paint : { angle: num(paint.angle), from: paint.from, to: paint.to };
}

// ── Style ───────────────────────────────────────────────────────────────────

/**
 * GPUI's styling calls, on every element and on a {@link Style}. Each sets one
 * key of the element's `style`; the keys stay GPUI's snake_case names.
 */
export abstract class Styled {
  /** The look so far, keyed as Astra reads it. */
  protected look: { [key: string]: Json } = {};

  /** Set one key of the look. */
  protected set(key: string, value: Json): this {
    this.look[key] = value;
    return this;
  }

  /** The look as Astra reads it, or `undefined` when nothing is set. */
  protected lookJson(): NodeJson | undefined {
    return Object.keys(this.look).length > 0 ? { ...this.look } : undefined;
  }

  // Layout.
  /** Lay the children out in a row. Without `flex`, `flexRow` or `flexCol` they stack as blocks, as in GPUI. */
  flex(): this {
    return this.set("direction", "row");
  }
  flexRow(): this {
    return this.set("direction", "row");
  }
  flexCol(): this {
    return this.set("direction", "col");
  }
  flexWrap(): this {
    return this.set("wrap", true);
  }
  itemsStart(): this {
    return this.set("items", "start");
  }
  itemsCenter(): this {
    return this.set("items", "center");
  }
  itemsEnd(): this {
    return this.set("items", "end");
  }
  itemsStretch(): this {
    return this.set("items", "stretch");
  }
  justifyStart(): this {
    return this.set("justify", "start");
  }
  justifyCenter(): this {
    return this.set("justify", "center");
  }
  justifyEnd(): this {
    return this.set("justify", "end");
  }
  justifyBetween(): this {
    return this.set("justify", "between");
  }
  justifyAround(): this {
    return this.set("justify", "around");
  }
  gap(px: number): this {
    return this.set("gap", num(px));
  }
  flex1(): this {
    return this.set("flex_1", true);
  }
  flexNone(): this {
    return this.set("flex_none", true);
  }
  flexGrow(): this {
    return this.set("flex_grow", true);
  }
  flexShrink0(): this {
    return this.set("flex_shrink_0", true);
  }

  // Spacing.
  p(px: number): this {
    return this.set("p", num(px));
  }
  px(px: number): this {
    return this.set("px", num(px));
  }
  py(px: number): this {
    return this.set("py", num(px));
  }
  pt(px: number): this {
    return this.set("pt", num(px));
  }
  pr(px: number): this {
    return this.set("pr", num(px));
  }
  pb(px: number): this {
    return this.set("pb", num(px));
  }
  pl(px: number): this {
    return this.set("pl", num(px));
  }
  mt(px: number): this {
    return this.set("mt", num(px));
  }
  mr(px: number): this {
    return this.set("mr", num(px));
  }
  mb(px: number): this {
    return this.set("mb", num(px));
  }
  ml(px: number): this {
    return this.set("ml", num(px));
  }

  // Size and place.
  w(length: Length): this {
    return this.set("w", lengthJson(length));
  }
  h(length: Length): this {
    return this.set("h", lengthJson(length));
  }
  /** Width and height at once. */
  size(length: Length): this {
    return this.w(length).h(length);
  }
  wFull(): this {
    return this.w(relative(1));
  }
  hFull(): this {
    return this.h(relative(1));
  }
  sizeFull(): this {
    return this.size(relative(1));
  }
  minW(length: Length): this {
    return this.set("min_w", lengthJson(length));
  }
  minH(length: Length): this {
    return this.set("min_h", lengthJson(length));
  }
  maxW(length: Length): this {
    return this.set("max_w", lengthJson(length));
  }
  maxH(length: Length): this {
    return this.set("max_h", lengthJson(length));
  }
  relative(): this {
    return this.set("position", "relative");
  }
  /** Out of the flow, placed by `top` / `right` / `bottom` / `left` in its parent. */
  absolute(): this {
    return this.set("position", "absolute");
  }
  top(length: Length): this {
    return this.set("top", lengthJson(length));
  }
  right(length: Length): this {
    return this.set("right", lengthJson(length));
  }
  bottom(length: Length): this {
    return this.set("bottom", lengthJson(length));
  }
  left(length: Length): this {
    return this.set("left", lengthJson(length));
  }

  // Surface.
  rounded(px: number): this {
    return this.set("rounded", num(px));
  }
  /** Round ends, however big the element is. */
  roundedFull(): this {
    return this.rounded(999);
  }
  bg(paint: Paint): this {
    return this.set("bg", paintJson(paint));
  }
  border(px: number): this {
    return this.set("border", num(px));
  }
  borderColor(color: string): this {
    return this.set("border_color", color);
  }
  opacity(opacity: number): this {
    return this.set("opacity", num(opacity));
  }
  shadowSm(): this {
    return this.set("shadow", "sm");
  }
  shadowMd(): this {
    return this.set("shadow", "md");
  }
  shadowLg(): this {
    return this.set("shadow", "lg");
  }
  overflowHidden(): this {
    return this.set("overflow_hidden", true);
  }

  // Text.
  textSize(px: number): this {
    return this.set("text_size", num(px));
  }
  lineHeight(px: number): this {
    return this.set("line_height", num(px));
  }
  textColor(color: string): this {
    return this.set("text_color", color);
  }
  /** 100–900; 400 is regular, 600 semibold. */
  fontWeight(weight: number): this {
    return this.set("font_weight", int(weight));
  }
  fontMono(): this {
    return this.set("font", "mono");
  }
  italic(): this {
    return this.set("italic", true);
  }
  textLeft(): this {
    return this.set("text_align", "left");
  }
  textCenter(): this {
    return this.set("text_align", "center");
  }
  textRight(): this {
    return this.set("text_align", "right");
  }
  /** One line, cut with an ellipsis. */
  truncate(): this {
    return this.set("truncate", true);
  }
  /** At most `lines` lines, the last cut with an ellipsis. */
  lineClamp(lines: number): this {
    return this.set("line_clamp", int(lines));
  }
}

/** A look: what {@link Styled}'s calls set. The argument of `hover` / `active`. */
export class Style extends Styled {
  /** The look as Astra reads it, or `undefined` when nothing is set. */
  toJSON(): NodeJson | undefined {
    return this.lookJson();
  }
}

// ── Elements ────────────────────────────────────────────────────────────────

/** Any element of a tree. */
export abstract class WidgetNode extends Styled {
  private nodeKey: string | undefined;

  /** A name that stays with this element from one tree to the next. */
  key(key: string): this {
    this.nodeKey = key;
    return this;
  }

  /** The element as Astra reads it. */
  abstract toJSON(): NodeJson;

  /** `type`, then `key` and `style` when set. */
  protected base(type: string): NodeJson {
    const node: NodeJson = { type };
    if (this.nodeKey !== undefined) node.key = this.nodeKey;
    const style = this.lookJson();
    if (style !== undefined) node.style = style;
    return node;
  }
}

/** A box: its children in a row with `flex`, in a column with `flexCol`. */
export class Div extends WidgetNode {
  private hoverLook: NodeJson | undefined;
  private activeLook: NodeJson | undefined;
  private click: string | undefined;
  private wheel: string | undefined;
  private pulseMs: number | undefined;
  private readonly kids: NodeJson[] = [];

  child(child: WidgetNode): this {
    this.kids.push(child.toJSON());
    return this;
  }

  children(children: Iterable<WidgetNode>): this {
    for (const child of children) this.child(child);
    return this;
  }

  /** The look under the pointer: `.hover((s) => s.bg("#ffffff1a"))`. */
  hover(look: (style: Style) => Style): this {
    this.hoverLook = look(new Style()).toJSON();
    return this;
  }

  /** The look while pressed. */
  active(look: (style: Style) => Style): this {
    this.activeLook = look(new Style()).toJSON();
    return this;
  }

  /** A click sends `action` to the plugin ({@link FLYOUT} opens the flyout instead). */
  onClick(action: string): this {
    this.click = action;
    return this;
  }

  /** A turn of the wheel sends `action` with a value: +1 a notch up, -1 a notch down. */
  onWheel(action: string): this {
    this.wheel = action;
    return this;
  }

  /** Fades in and out every `ms` milliseconds (200–20000). */
  pulse(ms: number): this {
    this.pulseMs = ms;
    return this;
  }

  toJSON(): NodeJson {
    const node = this.base("div");
    if (this.hoverLook !== undefined) node.hover = this.hoverLook;
    if (this.activeLook !== undefined) node.active = this.activeLook;
    if (this.click !== undefined) node.on_click = this.click;
    if (this.wheel !== undefined) node.on_wheel = this.wheel;
    if (this.pulseMs !== undefined) node.pulse = int(this.pulseMs);
    if (this.kids.length > 0) node.children = [...this.kids];
    return node;
  }
}

/** A box. */
export function div(): Div {
  return new Div();
}

/** A line (or a few) of text. */
export class Text extends WidgetNode {
  private pulseMs: number | undefined;

  constructor(private readonly content: string) {
    super();
  }

  /** Fades in and out every `ms` milliseconds (200–20000). */
  pulse(ms: number): this {
    this.pulseMs = ms;
    return this;
  }

  toJSON(): NodeJson {
    const node = this.base("text");
    node.text = this.content;
    if (this.pulseMs !== undefined) node.pulse = int(this.pulseMs);
    return node;
  }
}

/** A line (or a few) of text. */
export function text(content: string): Text {
  return new Text(content);
}

/** A picture the widget sends with itself ({@link Widget.image}), by its name. */
export class Img extends WidgetNode {
  private fit: "cover" | "contain" | "fill" | undefined;
  private pulseMs: number | undefined;

  constructor(private readonly src: string) {
    super();
  }

  /** Fill the box, cropping (the default). */
  objectCover(): this {
    this.fit = "cover";
    return this;
  }
  /** All of it inside the box. */
  objectContain(): this {
    this.fit = "contain";
    return this;
  }
  /** Stretched to the box. */
  objectFill(): this {
    this.fit = "fill";
    return this;
  }
  /** Fades in and out every `ms` milliseconds (200–20000). */
  pulse(ms: number): this {
    this.pulseMs = ms;
    return this;
  }

  toJSON(): NodeJson {
    const node = this.base("img");
    node.src = this.src;
    if (this.fit !== undefined) node.fit = this.fit;
    if (this.pulseMs !== undefined) node.pulse = int(this.pulseMs);
    return node;
  }
}

/** A picture the widget sends with itself ({@link Widget.image}), by its name. */
export function img(src: string): Img {
  return new Img(src);
}

/**
 * One of Astra's icons by name (`"media-play"`, `"media-pause"`, `"music"`, `"droplet"`…),
 * coloured by `textColor` and sized by `size`.
 */
export class Icon extends WidgetNode {
  private spinMs: number | undefined;
  private pulseMs: number | undefined;

  constructor(private readonly name: string) {
    super();
  }

  /** One turn every `ms` milliseconds (200–20000). */
  spin(ms: number): this {
    this.spinMs = ms;
    return this;
  }
  /** Fades in and out every `ms` milliseconds (200–20000). */
  pulse(ms: number): this {
    this.pulseMs = ms;
    return this;
  }

  toJSON(): NodeJson {
    const node = this.base("icon");
    node.name = this.name;
    if (this.spinMs !== undefined) node.spin = int(this.spinMs);
    if (this.pulseMs !== undefined) node.pulse = int(this.pulseMs);
    return node;
  }
}

/** One of Astra's icons by name. */
export function icon(name: string): Icon {
  return new Icon(name);
}

/**
 * Shapes drawn from SVG path data (`M L H V C Q A Z`, absolute and relative),
 * in the canvas's own pixels: rings, curves, bars, sparklines.
 */
export class Canvas extends WidgetNode {
  private readonly paths: NodeJson[] = [];

  /** `d` filled with `paint`. */
  fill(d: string, paint: Paint): this {
    this.paths.push({ d, color: paintJson(paint) });
    return this;
  }

  /** `d` stroked `width` px wide with `paint`. */
  stroke(d: string, width: number, paint: Paint): this {
    this.paths.push({ d, stroke: num(width), color: paintJson(paint) });
    return this;
  }

  /** `d` stroked in dashes: `dash` is on, off, on, off… in px (at most 8 values). */
  dashed(d: string, width: number, paint: Paint, dash: Iterable<number>): this {
    this.paths.push({ d, stroke: num(width), color: paintJson(paint), dash: [...dash].map(num) });
    return this;
  }

  toJSON(): NodeJson {
    const node = this.base("canvas");
    node.paths = [...this.paths];
    return node;
  }
}

/** Shapes drawn from SVG path data. */
export function canvas(): Canvas {
  return new Canvas();
}

/**
 * A bar filled to `value` (0–1). With `perSecond`, Astra runs it on by itself
 * (a timer, a track's position) until the next tree.
 */
export class Progress extends WidgetNode {
  private rate = 0;
  private paint: Paint = "ink";

  constructor(private readonly value: number) {
    super();
  }

  /** How much of the bar a second adds (negative counts down), -10 to 10. */
  perSecond(rate: number): this {
    this.rate = rate;
    return this;
  }

  /** The filled part's paint (the bar's own `bg` is its track). */
  fill(paint: Paint): this {
    this.paint = paint;
    return this;
  }

  toJSON(): NodeJson {
    const node = this.base("progress");
    node.value = num(this.value);
    if (this.rate !== 0) node.per_second = num(this.rate);
    node.fill = paintJson(this.paint);
    return node;
  }
}

/** A bar filled to `value` (0–1). */
export function progress(value: number): Progress {
  return new Progress(value);
}

/** The time now in `format` (strftime: `"%H:%M"`, `"%a %d"`), kept current by Astra. */
export class Clock extends WidgetNode {
  constructor(private readonly format: string) {
    super();
  }

  toJSON(): NodeJson {
    const node = this.base("clock");
    node.format = this.format;
    return node;
  }
}

/** The time now in `format` (strftime), kept current by Astra. */
export function clock(format: string): Clock {
  return new Clock(format);
}

// ── A widget and its set ────────────────────────────────────────────────────

/** The formats a widget draws, as `[[native_widgets]] formats` names them. */
export type NativeWidgetFormat =
  | "bar.s"
  | "bar.m"
  | "bar.l"
  | "island.s"
  | "island.m"
  | "island.l"
  | "flyout";

/** One widget as the daemon receives it (`PluginNativeWidget`). */
export interface NativeWidgetWire {
  id: string;
  treeJson: string;
  images: Record<string, Uint8Array>;
}

/** Every widget the plugin draws now (`PluginNativeWidgets`). */
export interface NativeWidgetsWire {
  widgets: NativeWidgetWire[];
}

/**
 * One widget: a tree for each format it draws, and the pictures they name. The
 * `id` and the formats are the ones its `[[native_widgets]]` entry lists.
 */
export class Widget {
  private readonly trees = new Map<NativeWidgetFormat, NodeJson>();
  private readonly images = new Map<string, Uint8Array>();

  constructor(readonly id: string) {}

  /** 48 × 48 on the taskbar. */
  barS(tree: WidgetNode): this {
    return this.tree("bar.s", tree);
  }
  /** 120 × 48 on the taskbar. */
  barM(tree: WidgetNode): this {
    return this.tree("bar.m", tree);
  }
  /** 240 × 48 on the taskbar. */
  barL(tree: WidgetNode): this {
    return this.tree("bar.l", tree);
  }
  /** 124 × 128 on the island's Home: 2 × 2 of its cells. */
  islandS(tree: WidgetNode): this {
    return this.tree("island.s", tree);
  }
  /** 256 × 128 on the island's Home: 4 × 2 of its cells. */
  islandM(tree: WidgetNode): this {
    return this.tree("island.m", tree);
  }
  /** 256 × 264 on the island's Home: 4 × 4 of its cells. */
  islandL(tree: WidgetNode): this {
    return this.tree("island.l", tree);
  }
  /** 320 wide, opened above the widget on the bar (beside it on the island) by the action {@link FLYOUT}; its root's `h` (80–480) is its height. */
  flyout(tree: WidgetNode): this {
    return this.tree("flyout", tree);
  }

  private tree(format: NativeWidgetFormat, tree: WidgetNode): this {
    this.trees.set(format, tree.toJSON());
    return this;
  }

  /** A picture an `img(name)` shows: PNG, JPEG or WebP bytes, at most 512 px a side. */
  image(name: string, bytes: Uint8Array): this {
    this.images.set(name, bytes);
    return this;
  }

  /** The trees as Astra reads them. */
  treeJson(): string {
    const trees: { [format: string]: Json } = {};
    for (const format of [...this.trees.keys()].sort()) trees[format] = this.trees.get(format)!;
    return JSON.stringify({ v: VERSION, trees });
  }

  /** The widget as the daemon receives it. */
  toWire(): NativeWidgetWire {
    return { id: this.id, treeJson: this.treeJson(), images: Object.fromEntries(this.images) };
  }
}

/** A click or a wheel turn on a widget. */
export interface WidgetAction {
  widgetId: string;
  /** The `onClick` / `onWheel` name. */
  action: string;
  /** A wheel turn's notches (+ up, - down); absent for a click. */
  value?: number;
}

/** The daemon's `PluginNativeWidgetAction` as the hook receives it. */
export function widgetActionFromWire(w: Record<string, unknown>): WidgetAction {
  const action: WidgetAction = {
    widgetId: typeof w.widgetId === "string" ? w.widgetId : "",
    action: typeof w.action === "string" ? w.action : "",
  };
  // `optional double`: absent for a click. protobufjs leaves a field of a
  // synthetic oneof unset rather than defaulting it to 0.
  if (typeof w.value === "number") action.value = w.value;
  return action;
}

/** What the plugin draws now, served as the `NativeWidgetSubscribe` stream. */
export class NativeWidgetPublisher {
  private current: NativeWidgetsWire = { widgets: [] };
  private version = 0;
  private readonly waiters = new Set<() => void>();

  /**
   * Replace every widget's trees. A widget left out shows nothing until it is
   * sent again. Publishing faster than about ten times a second is fine: Astra
   * reads the latest.
   */
  publish(widgets: Iterable<Widget>): void {
    this.current = { widgets: [...widgets].map((w) => w.toWire()) };
    this.version += 1;
    const waiters = [...this.waiters];
    this.waiters.clear();
    for (const wake of waiters) wake();
  }

  /** The latest set, as Astra will receive it. */
  latest(): NativeWidgetsWire {
    return this.current;
  }

  /** Whether anything was ever published. */
  get published(): boolean {
    return this.version > 0;
  }

  /** The latest set now, then on every publish, until `signal` aborts. */
  async *stream(signal?: AbortSignal): AsyncGenerator<NativeWidgetsWire> {
    let seen = this.version;
    yield this.current;
    while (!signal?.aborted) {
      if (this.version === seen) {
        await new Promise<void>((resolve) => {
          // An abort takes its waiter back out, or a subscriber that went away
          // would stay in the set until the next publish.
          const wake = () => {
            signal?.removeEventListener("abort", wake);
            this.waiters.delete(wake);
            resolve();
          };
          this.waiters.add(wake);
          signal?.addEventListener("abort", wake, { once: true });
        });
      }
      if (signal?.aborted) return;
      seen = this.version;
      yield this.current;
    }
  }
}
