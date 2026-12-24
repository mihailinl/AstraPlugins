/**
 * The `native_widgets` capability: the tree builder, the publisher, and the two
 * hooks through the SDK's real dispatch.
 *
 * The builder is held to `testdata/native-widget/kitchen-sink.json` — what the
 * Rust SDK writes for the same widget — so the question it answers is "do the
 * SDKs write one tree alike". The wire half runs at level 2, because the one
 * thing level 1 cannot see is protobuf's `optional double`: a click must arrive
 * with NO value, not with a 0 a wheel could also send.
 *
 * Run: `bun run test`.
 */

import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { after, test } from "node:test";

const require = createRequire(import.meta.url);
const HERE = path.dirname(fileURLToPath(import.meta.url));

const {
  Plugin,
  NativeWidgetPublisher,
  Widget,
  canvas,
  clock,
  div,
  icon,
  img,
  linearGradient,
  nativeWidget,
  plugin,
  progress,
  relative,
  auto,
  text,
} = require("../dist/index.js");
const { FakeWritableCall, Harness, MockDaemon } = require("../dist/testing/index.js");

/**
 * `testdata/` sits at the repository root, two levels up from `tools/`. It is
 * not in the npm tarball, so a run from a checkout is the only run that can
 * compare; without the file this test proves nothing, so it fails.
 */
const GOLDEN = path.resolve(HERE, "..", "..", "testdata", "native-widget", "kitchen-sink.json");

/** The Rust SDK's `kitchen_sink()`, call for call. */
function kitchenSink() {
  const bar = div()
    .flex()
    .itemsCenter()
    .justifyBetween()
    .gap(8)
    .px(12)
    .py(4)
    .sizeFull()
    .rounded(10)
    .bg(linearGradient(120, "#ff7a59", "#f2416b"))
    .border(1)
    .borderColor("#ffffff33")
    .shadowMd()
    .overflowHidden()
    .opacity(0.95)
    .hover((s) => s.opacity(0.9))
    .active((s) => s.opacity(0.8))
    .onClick("toggle")
    .onWheel("volume")
    .key("root")
    .child(icon("play").size(16).textColor("#ffffff").spin(1200))
    .child(
      div()
        .flexCol()
        .flex1()
        .minW(0)
        .child(text("Focus").textSize(13).fontWeight(600).lineHeight(16).truncate().textColor("info"))
        .child(text("25 minutes left").textSize(11).italic().lineClamp(2).textColor("ink_muted").pulse(900))
        .child(
          progress(0.3)
            .perSecond(-0.001)
            .fill("success")
            .bg("#ffffff40")
            .h(3)
            .w(relative(0.5))
            .roundedFull(),
        ),
    )
    .child(img("art").objectCover().size(28).rounded(6).key("cover"))
    .child(
      canvas()
        .size(28)
        .fill("M0 0 L28 0 L28 28 Z", "info")
        .stroke("M14 2 A12 12 0 1 1 13.9 2", 3, "#ffffff")
        .dashed("M0 27 L28 27", 1, "ink_muted", [2, 2]),
    )
    .child(clock("%H:%M").fontMono().textRight());
  const flyout = div()
    .flexCol()
    .gap(12)
    .p(16)
    .h(160)
    .relative()
    .child(text("Focus timer").textSize(16).fontWeight(600).textCenter())
    .child(div().absolute().top(8).right(8).child(icon("x")));
  return new Widget("timer")
    .barM(bar)
    .flyout(flyout)
    .image("art", new Uint8Array([0x89, 0x50, 0x4e, 0x47]));
}

test("every SDK writes the kitchen sink the same", () => {
  assert.ok(fs.existsSync(GOLDEN), `${GOLDEN} is missing`);
  const golden = JSON.parse(fs.readFileSync(GOLDEN, "utf8"));
  const built = JSON.parse(kitchenSink().treeJson());
  assert.deepEqual(built, golden);
  // Floors, so a golden somebody emptied cannot pass as agreement.
  assert.equal(built.trees["bar.m"].hover.opacity, 0.9);
  assert.equal(built.trees["bar.m"].children[1].children[2].style.w, "50%");
});

test("an empty look is left out", () => {
  const tree = JSON.parse(new Widget("w").barS(div()).treeJson());
  assert.deepEqual(tree, { v: nativeWidget.VERSION, trees: { "bar.s": { type: "div" } } });
  const hovered = JSON.parse(new Widget("w").barS(div().hover((s) => s)).treeJson());
  assert.deepEqual(hovered.trees["bar.s"], { type: "div" });
});

test("lengths read as Astra reads them", () => {
  const look = (el) => JSON.parse(new Widget("w").barS(el).treeJson()).trees["bar.s"].style;
  assert.deepEqual(look(div().w(relative(0.3)).h(relative(1.5)).minW(auto()).maxW(relative(0.125))), {
    w: "30%",
    h: "full",
    min_w: "auto",
    max_w: "12.5%",
  });
  assert.equal(look(div().w(Number.NaN)).w, null, "a number that is not finite is null, which Astra refuses");
});

test("a child is copied in: changing it afterwards changes nothing built", () => {
  const label = text("a");
  const row = div().child(label);
  label.textSize(99);
  assert.deepEqual(row.toJSON().children, [{ type: "text", text: "a" }]);
});

test("the stream serves the latest now and on every publish, and lets go on abort", async () => {
  const publisher = new NativeWidgetPublisher();
  const abort = new AbortController();
  const stream = publisher.stream(abort.signal);
  assert.deepEqual((await stream.next()).value.widgets, []);
  publisher.publish([new Widget("a").barS(text("1")).image("p", new Uint8Array([1]))]);
  const set = (await stream.next()).value;
  assert.equal(set.widgets[0].id, "a");
  assert.deepEqual([...set.widgets[0].images.p], [1]);
  assert.equal(publisher.latest().widgets.length, 1);
  const pending = stream.next();
  abort.abort();
  assert.equal((await pending).done, true);
  assert.equal(publisher.waiters.size, 0, "an aborted subscriber left its waiter behind");
});

/** A focus timer whose bar toggles on a click and records every action. */
class Timer extends Plugin {
  running = false;
  actions = [];
  draw() {
    this.nativeWidgets.publish([
      new Widget("timer").barM(div().onClick("toggle").onWheel("volume").child(icon(this.running ? "pause" : "play"))),
    ]);
  }
  async onStart() {
    this.draw();
  }
  async nativeWidgetAction(action) {
    this.actions.push(action);
    if (action.action === "toggle") {
      this.running = !this.running;
      this.draw();
    }
  }
}

test("a click reaches the hook, and the redraw is what the daemon reads", async () => {
  const timer = new Timer();
  const h = await Harness.create(timer).start();
  const icon0 = () => JSON.parse(h.nativeWidgets().widgets[0].treeJson).trees["bar.m"].children[0].name;
  assert.equal(icon0(), "play");
  await h.unary("NativeWidgetAction", { widgetId: "timer", action: "toggle" });
  assert.equal(icon0(), "pause");
  assert.deepEqual(timer.actions, [{ widgetId: "timer", action: "toggle" }]);
});

test("a plugin that draws no widgets says so", async () => {
  const h = await Harness.create(plugin({})).start();
  const call = await h.serverStream("NativeWidgetSubscribe", {});
  assert.equal(call.status?.code, 12, "UNIMPLEMENTED");
  const status = await h.unaryStatus("NativeWidgetAction", { widgetId: "x", action: "toggle" });
  assert.equal(status?.code, 12, "UNIMPLEMENTED");
});

test("the daemon's word is enough to serve a display-only widget", async () => {
  // No action hook and nothing published yet: only the manifest says so.
  const saved = process.env.ASTRA_PLUGIN_CAPABILITIES;
  process.env.ASTRA_PLUGIN_CAPABILITIES = "tools, native_widgets";
  try {
    const h = await Harness.create(plugin({})).start();
    // `serverStream` waits for the end, and this stream ends only when the
    // daemon goes away — so the handler is driven by hand and then cancelled.
    const call = new FakeWritableCall({});
    const served = h["handler"]("NativeWidgetSubscribe")(call);
    await new Promise((r) => setImmediate(r));
    assert.deepEqual(call.written, [{ widgets: [] }]);
    call.emit("cancelled");
    await served;
    await call.done();
    assert.equal(call.status, null, "a cancelled subscription ends, it does not fail");
  } finally {
    if (saved === undefined) delete process.env.ASTRA_PLUGIN_CAPABILITIES;
    else process.env.ASTRA_PLUGIN_CAPABILITIES = saved;
  }
});

// ── Level 2: real gRPC, real protobuf ──

const started = [];
after(async () => {
  for (const d of started) await d.stop();
});

/** The messages of a server stream, one `await next()` at a time. */
function reader(stream) {
  const queue = [];
  const waiting = [];
  stream.on("data", (m) => {
    const w = waiting.shift();
    if (w) w(m);
    else queue.push(m);
  });
  stream.on("error", () => {});
  return () => (queue.length ? Promise.resolve(queue.shift()) : new Promise((r) => waiting.push(r)));
}

test("over the wire: registration, the stream, a click and a wheel turn", async () => {
  const d = await MockDaemon.start();
  started.push(d);
  const timer = new Timer();
  const wire = await d.launch(timer);
  assert.ok(d.registrations[0].capabilities.includes("native_widgets"), "registered without native_widgets");

  // The stub and its spawn-token metadata are WirePlugin's own; a stream the
  // test reads a message at a time needs them directly.
  const stream = wire.stub.NativeWidgetSubscribe.call(wire.stub, {}, wire.metadata);
  const next = reader(stream);
  const first = await next();
  assert.equal(first.widgets[0].id, "timer");
  assert.equal(JSON.parse(first.widgets[0].treeJson).trees["bar.m"].children[0].name, "play");

  await wire.unary("NativeWidgetAction", { widgetId: "timer", action: "toggle" });
  const second = await next();
  assert.equal(JSON.parse(second.widgets[0].treeJson).trees["bar.m"].children[0].name, "pause");

  await wire.unary("NativeWidgetAction", { widgetId: "timer", action: "volume", value: -2 });
  assert.deepEqual(timer.actions, [
    { widgetId: "timer", action: "toggle" },
    { widgetId: "timer", action: "volume", value: -2 },
  ]);
  assert.ok(!("value" in timer.actions[0]), "a click carries no value, not a 0");

  stream.cancel();
  for (let i = 0; i < 100 && timer.nativeWidgets.waiters.size > 0; i++) {
    await new Promise((r) => setTimeout(r, 10));
  }
  assert.equal(timer.nativeWidgets.waiters.size, 0, "a cancelled subscription left its waiter behind");
});
