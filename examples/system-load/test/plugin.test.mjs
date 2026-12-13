/**
 * The tests for System Load.
 *
 * `pretest` bundles `src/plugin.ts` with the SDK left EXTERNAL, so the plugin
 * under test and the harness testing it are the same copy of the SDK.
 *
 * Two kinds: the plugin through the SDK's harness (`h.nativeWidgets()` is the
 * first set Astra reads on `NativeWidgetSubscribe`), and the widget's tree for
 * a reading the test writes, so the design and Astra's limits are checked on
 * numbers that do not move.
 *
 * Run: `bun run test`.
 */

import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";

const require = createRequire(import.meta.url);

const { app, systemWidget, sparkline, busyShare, memoryDetail, percent, WINDOW } = require("../dist/plugin.cjs");
const { Harness } = require("astra-plugin-sdk/testing");

const GIB = 1024 ** 3;

/** A minute of made-up load ending at 23%, 13.1 of 32 GB in use, the disk 68% full. */
const READING = {
  cpu: Array.from({ length: WINDOW }, (_, i) => (i === WINDOW - 1 ? 0.23 : 0.2 + 0.1 * Math.sin(i / 5))),
  memory: { used: 13.1 * GIB, total: 32 * GIB },
  disk: 0.68,
};

const trees = (widget) => JSON.parse(widget.treeJson()).trees;
const texts = (node) =>
  node.type === "text" ? [node.text] : (node.children ?? []).flatMap((child) => texts(child));

// ── through the harness ──────────────────────────────────────────────────────

test("the widget is published as soon as the plugin starts, with this machine's numbers", async () => {
  const h = await Harness.create(app).start();
  try {
    const set = h.nativeWidgets();
    assert.deepEqual(set.widgets.map((w) => w.id), ["system"], "the one widget plugin.toml lists");
    const tree = JSON.parse(set.widgets[0].treeJson);
    assert.equal(tree.v, 1);
    assert.deepEqual(Object.keys(tree.trees).sort(), ["bar.l", "flyout"], "the formats plugin.toml lists");
    const bar = tree.trees["bar.l"];
    assert.equal(bar.on_click, "flyout", "a click opens the flyout, Astra's own action");
    // The RAM figure is real: a percentage, and the flyout's detail in GB.
    assert.match(texts(bar).join(" "), /^CPU \S+ RAM \d{1,3}%$/);
    assert.match(texts(tree.trees.flyout).join(" "), /Memory \d+\.\d of \d+ GB/);
  } finally {
    await h.shutdown();
  }
});

test("a second later the CPU has been sampled", async () => {
  const h = await Harness.create(app).start();
  try {
    await new Promise((resolve) => setTimeout(resolve, 1300));
    const bar = JSON.parse(h.nativeWidgets().widgets[0].treeJson).trees["bar.l"];
    assert.match(texts(bar)[1], /^\d{1,3}%$/);
  } finally {
    await h.shutdown();
  }
});

// ── the pieces ───────────────────────────────────────────────────────────────

test("the sparkline is the design's, and right-aligned while the minute fills", () => {
  // The same three points as the design's own test (astra-dock widgets.rs).
  const { line, fill } = sparkline([0, 1, 0.5], 3, 10, 12);
  assert.equal(line, "M0.0 11.0 L5.0 1.0 L10.0 6.0");
  assert.ok(fill.startsWith(line) && fill.endsWith("Z"));
  // Two seconds of a minute sit at the right edge, not stretched across it.
  assert.ok(sparkline([0.5, 0.5], 60, 288, 72).line.startsWith("M283.1 "));
  assert.equal(sparkline([0.5], 60, 288, 72), null, "one point is not a line");
});

test("the CPU's share is its busy time between two readings", () => {
  assert.equal(busyShare({ idle: 100, total: 200 }, { idle: 150, total: 400 }), 0.75);
  assert.equal(busyShare({ idle: 100, total: 200 }, { idle: 100, total: 200 }), null);
  assert.equal(percent(0.234), "23%");
  assert.equal(memoryDetail(13.1 * GIB, 32 * GIB), "13.1 of 32 GB");
});

// ── the design ───────────────────────────────────────────────────────────────

test("the bar is the approved design", () => {
  const bar = trees(systemWidget(READING))["bar.l"];
  assert.equal(bar.style.bg, "#101418");
  assert.equal(bar.style.border_color, "#ffffff14");
  assert.equal(bar.hover.bg, "#161c22");
  assert.deepEqual(texts(bar), ["CPU", "23%", "RAM", "41%"]);
  const [, spark, ram] = bar.children;
  assert.deepEqual(spark.style, { w: 96, h: 28, flex_none: true });
  assert.deepEqual(spark.paths.map((p) => p.color), [
    { angle: 180, from: "#5eead44d", to: "#5eead400" },
    "#5eead4",
  ]);
  const meter = ram.children[1];
  assert.equal(meter.type, "progress");
  assert.ok(Math.abs(meter.value - 13.1 / 32) < 1e-9);
  assert.deepEqual(meter.fill, { angle: 90, from: "#818cf8", to: "#c084fc" });
});

test("the flyout is the approved design without the GPU, and without the disk where Node cannot read it", () => {
  const flyout = trees(systemWidget(READING)).flyout;
  assert.equal(flyout.style.h, 253);
  assert.equal(flyout.style.bg, "#0d1115");
  assert.deepEqual(texts(flyout), ["System", "CPU, last minute", "23%", "Memory", "13.1 of 32 GB", "Disk", "68%"]);
  assert.equal(flyout.children[0].children[1].type, "clock");
  assert.equal(flyout.children[0].children[1].format, "%H:%M");

  const noDisk = trees(systemWidget({ ...READING, disk: null })).flyout;
  assert.equal(noDisk.style.h, 214);
  assert.deepEqual(texts(noDisk).slice(-2), ["Memory", "13.1 of 32 GB"]);
});

test("before the first sample the CPU reads as a dash over a flat line", () => {
  const bar = trees(systemWidget({ ...READING, cpu: [] }))["bar.l"];
  assert.equal(texts(bar)[1], "–");
  assert.equal(bar.children[1].paths.length, 1);
});

// ── Astra's limits ───────────────────────────────────────────────────────────

const TOKENS = new Set(["ink", "ink_muted", "bg", "hairline", "track", "success", "warning", "danger", "info"]);
const HEX = /^#(?:[0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i;

function* walk(node, depth = 1) {
  yield [node, depth];
  for (const child of node.children ?? []) yield* walk(child, depth + 1);
}

function* colours(node) {
  const paints = [];
  for (const look of [node.style, node.hover, node.active]) {
    if (look) paints.push(look.bg, look.text_color, look.border_color);
  }
  paints.push(node.fill, ...(node.paths ?? []).map((p) => p.color));
  for (const paint of paints) {
    if (paint === undefined) continue;
    if (typeof paint === "object") yield* [paint.from, paint.to];
    else yield paint;
  }
}

test("every tree stays inside Astra's limits", () => {
  for (const reading of [READING, { ...READING, cpu: [], disk: null }, { ...READING, cpu: [1, 0, 1, 0] }]) {
    const widget = systemWidget(reading);
    assert.ok(Buffer.byteLength(widget.treeJson()) <= 64 * 1024, "a widget's trees: 64 KiB");
    for (const [format, root] of Object.entries(trees(widget))) {
      const nodes = [...walk(root)];
      assert.ok(nodes.length <= 300, `${format}: 300 nodes`);
      assert.ok(Math.max(...nodes.map(([, depth]) => depth)) <= 24, `${format}: depth 24`);
      for (const [node] of nodes) {
        assert.ok(["div", "text", "canvas", "progress", "clock"].includes(node.type), node.type);
        assert.ok((node.text ?? "").length <= 200);
        if (node.type === "progress") assert.ok(node.value >= 0 && node.value <= 1);
        if (node.type === "canvas") {
          assert.ok(node.paths.length >= 1 && node.paths.length <= 32);
          for (const path of node.paths) assert.ok(Buffer.byteLength(path.d) <= 8 * 1024);
        }
        for (const colour of colours(node)) assert.ok(TOKENS.has(colour) || HEX.test(colour), colour);
      }
    }
  }
});
