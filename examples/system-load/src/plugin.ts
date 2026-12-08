// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

/**
 * System Load — the TypeScript example of `native_widgets`.
 *
 * The plugin draws nothing itself: it sends a TREE — GPUI's building blocks
 * (boxes, texts, canvases, progress bars, a clock) as data — and Astra draws
 * it on the taskbar. A click on the bar is `onClick("flyout")`, Astra's own
 * action: Astra opens the widget's `flyout` tree above it, and nothing reaches
 * the plugin, so this plugin takes no actions at all.
 *
 * The numbers are real and need no dependency: the CPU from `os.cpus()` time
 * deltas, sampled once a second; memory from `os.totalmem()` / `os.freemem()`;
 * the system disk from `fs.statfsSync`. Each second the whole set is published
 * again — Astra reads the latest, and reads at most about ten a second.
 *
 * The definition is exported rather than run here; `index.ts` is the entrypoint
 * and `test/plugin.test.mjs` drives this module through the SDK's harness.
 */

import * as fs from "node:fs";
import * as os from "node:os";
import { clearInterval, setInterval } from "node:timers";

import {
  NATIVE_WIDGET_FLYOUT,
  NativeWidgetPublisher,
  Widget,
  canvas,
  clock,
  div,
  linearGradient,
  plugin,
  progress,
  text,
} from "astra-plugin-sdk";

/** The widget's id, as `[[native_widgets]]` in plugin.toml lists it. */
export const WIDGET = "system";
/** CPU samples kept, one a second: the flyout's minute. */
export const WINDOW = 60;
/** The bar's sparkline: the last 40 seconds. */
export const BAR_WINDOW = 40;

const MUTED = "#8fa3b5";
const BRIGHT = "#e8f1f8";
const MINT = "#5eead4";
const GIB = 1024 ** 3;

/** What one draw shows. */
export interface Reading {
  /** The CPU's busy share (0–1), one a second, oldest first. */
  cpu: number[];
  /** Bytes of memory in use, and in all. */
  memory: { used: number; total: number };
  /** The system disk's used share (0–1); `null` where Node cannot tell. */
  disk: number | null;
}

/** The CPU's time counters, summed over every core. */
export interface CpuTimes {
  idle: number;
  total: number;
}

const clamp01 = (n: number): number => (Number.isFinite(n) ? Math.min(1, Math.max(0, n)) : 0);

export function cpuTimes(cpus: os.CpuInfo[] = os.cpus()): CpuTimes {
  let idle = 0;
  let total = 0;
  for (const { times } of cpus) {
    idle += times.idle;
    total += times.user + times.nice + times.sys + times.idle + times.irq;
  }
  return { idle, total };
}

/** The share of the time between two readings the CPU was busy; `null` with nothing between them. */
export function busyShare(before: CpuTimes, after: CpuTimes): number | null {
  const total = after.total - before.total;
  if (!(total > 0)) return null;
  return clamp01(1 - (after.idle - before.idle) / total);
}

/** `23%`. */
export function percent(share: number): string {
  return `${Math.round(clamp01(share) * 100)}%`;
}

/** `13.1 of 32 GB`. */
export function memoryDetail(used: number, total: number): string {
  return `${(used / GIB).toFixed(1)} of ${Math.round(total / GIB)} GB`;
}

/** The drive the system runs from: `C:\` (or wherever Windows is), else `/`. */
function systemRoot(): string {
  return process.platform === "win32" ? `${process.env.SystemDrive ?? "C:"}\\` : "/";
}

/** The used share of the disk `root` is on, or `null` when Node cannot say (`statfs` is Node 18.15+). */
export function diskShare(root: string = systemRoot()): number | null {
  try {
    const { blocks, bfree } = fs.statfsSync(root);
    return blocks > 0 ? clamp01((blocks - bfree) / blocks) : null;
  } catch {
    return null;
  }
}

/**
 * A sparkline through `values` (0–1) in a `w` × `h` box with room for `window`
 * of them, the newest at the right edge: the line, and the same closed down to
 * the bottom for its fill. `null` until there are two points to join.
 */
export function sparkline(
  values: readonly number[],
  window: number,
  w: number,
  h: number,
): { line: string; fill: string } | null {
  const shown = values.slice(-window);
  if (shown.length < 2) return null;
  const step = w / (Math.max(window, 2) - 1);
  const x0 = (window - shown.length) * step;
  const line = shown
    .map((v, i) => {
      const x = x0 + i * step;
      const y = h - 1 - clamp01(v) * (h - 2);
      return `${i === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`;
    })
    .join(" ");
  const fill = `${line} L${w.toFixed(1)} ${h.toFixed(1)} L${x0.toFixed(1)} ${h.toFixed(1)} Z`;
  return { line, fill };
}

/** A canvas with the CPU's sparkline in it, or a faint baseline until there is one. */
function spark(values: readonly number[], window: number, w: number, h: number, stroke: number, glow: string) {
  const area = canvas().w(w).h(h);
  const path = sparkline(values, window, w, h);
  if (path === null) return area.stroke(`M0 ${h - 1} L${w} ${h - 1}`, 1, "#ffffff14");
  return area
    .fill(path.fill, linearGradient(180, glow, "#5eead400"))
    .stroke(path.line, stroke, MINT);
}

/** One meter of the flyout: its name and detail over a thin bar. */
function meter(name: string, share: number, detail: string, from: string, to: string) {
  return div()
    .flexCol()
    .gap(5)
    .child(
      div()
        .flex()
        .justifyBetween()
        .child(text(name).textSize(12).textColor(MUTED))
        .child(text(detail).textSize(12).fontWeight(600).textColor(BRIGHT)),
    )
    .child(progress(clamp01(share)).fill(linearGradient(90, from, to)).h(4).bg("#ffffff14").rounded(2));
}

/** The flyout's height: 292 with the design's three meters, 39 less for each one not shown. */
function flyoutHeight(meters: number): number {
  return 292 - 39 * (3 - meters);
}

/** The widget for one reading: the approved design, with real numbers in it. */
export function systemWidget(reading: Reading): Widget {
  const cpu = reading.cpu.slice(-WINDOW);
  const now = cpu.length > 0 ? percent(cpu[cpu.length - 1]) : "–";
  const { used, total } = reading.memory;
  const memory = total > 0 ? clamp01(used / total) : 0;

  const bar = div()
    .flex()
    .itemsCenter()
    .gap(12)
    .px(16)
    .wFull()
    .hFull()
    .bg("#101418")
    .border(1)
    .borderColor("#ffffff14")
    .hover((s) => s.bg("#161c22"))
    .onClick(NATIVE_WIDGET_FLYOUT)
    .child(
      div()
        .flexCol()
        .w(36)
        .flexNone()
        .child(text("CPU").textSize(11).lineHeight(13).textColor(MUTED))
        .child(text(now).textSize(15).lineHeight(18).fontWeight(600).textColor(BRIGHT)),
    )
    .child(spark(cpu, BAR_WINDOW, 96, 28, 1.5, "#5eead44d").flexNone())
    .child(
      div()
        .flexCol()
        .gap(5)
        .flex1()
        .child(
          div()
            .flex()
            .justifyBetween()
            .child(text("RAM").textSize(11).textColor(MUTED))
            .child(text(percent(memory)).textSize(11).fontWeight(600).textColor(BRIGHT)),
        )
        .child(progress(memory).fill(linearGradient(90, "#818cf8", "#c084fc")).h(4).bg("#ffffff1a").rounded(2)),
    );

  // The design's GPU meter is left out: Node cannot measure it without a dependency.
  const meters = [meter("Memory", memory, memoryDetail(used, total), "#818cf8", "#c084fc")];
  if (reading.disk !== null) {
    meters.push(meter("Disk", reading.disk, percent(reading.disk), "#f59e0b", "#f97316"));
  }
  const flyout = div()
    .flexCol()
    .gap(14)
    .p(16)
    .wFull()
    .h(flyoutHeight(meters.length))
    .bg("#0d1115")
    .child(
      div()
        .flex()
        .justifyBetween()
        .itemsCenter()
        .child(text("System").textSize(15).fontWeight(600).textColor(BRIGHT))
        .child(clock("%H:%M").textSize(12).textColor(MUTED)),
    )
    .child(
      div()
        .flexCol()
        .gap(6)
        .child(
          div()
            .flex()
            .justifyBetween()
            .child(text("CPU, last minute").textSize(12).textColor(MUTED))
            .child(text(now).textSize(12).fontWeight(600).textColor(MINT)),
        )
        .child(spark(cpu, WINDOW, 288, 72, 2, "#5eead440")),
    )
    .children(meters);

  return new Widget(WIDGET).barL(bar).flyout(flyout);
}

// ── The sampler ──────────────────────────────────────────────────────────────

const widgets = new NativeWidgetPublisher();
const history: number[] = [];
let last: CpuTimes | null = null;
let ticker: ReturnType<typeof setInterval> | undefined;

/** This second's reading: the CPU since the last one, the memory and the disk now. */
function read(): Reading {
  const times = cpuTimes();
  const share = last === null ? null : busyShare(last, times);
  last = times;
  if (share !== null) {
    history.push(share);
    if (history.length > WINDOW) history.shift();
  }
  const total = os.totalmem();
  return {
    cpu: [...history],
    memory: { used: total - os.freemem(), total },
    disk: diskShare(),
  };
}

/** Publish the WHOLE set — this plugin's one widget, with this second's numbers. */
function draw(): void {
  widgets.publish([systemWidget(read())]);
}

export const app = plugin({
  id: "system-load",

  // Only a publisher: the one click the widget offers is Astra's own `flyout`,
  // which never reaches the plugin, so there is no `action` to answer.
  nativeWidgets: { publisher: widgets },

  onStart: () => {
    draw();
    if (ticker === undefined) {
      ticker = setInterval(draw, 1000);
      // The plugin's server keeps the process alive; this timer need not.
      ticker.unref();
    }
  },

  onShutdown: () => {
    if (ticker !== undefined) clearInterval(ticker);
    ticker = undefined;
  },
});
