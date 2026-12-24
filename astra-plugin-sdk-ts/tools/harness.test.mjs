/**
 * Level-1 harness tests: the harness itself, and the SDK behaviour it exposes.
 *
 * Each of these was written by breaking the thing it checks and watching it go
 * red; a test that cannot fail is worse than no test. The STT one is the
 * pointed example — with the SDK's queue bound lowered to 32, the utterance
 * arrives truncated and `full utterance survives back-pressure` fails, which is
 * the bug `spec/limits.yaml` was written to end.
 *
 * Run: `npm test`.
 */

import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";

const require = createRequire(import.meta.url);

const { Plugin, plugin, tool, s, NotConfigured, RateLimited } = require("../dist/index.js");
const {
  Harness,
  RecordingHost,
  utteranceChunks,
  totalBytes,
  checksum,
  firehoseEvents,
} = require("../dist/testing/index.js");
const { STT_AUDIO_CHANNEL_CAPACITY } = require("../dist/generated/limits.js");

// ── a plugin to test the harness with ────────────────────────────────────────

function demo() {
  const seen = [];
  const app = plugin({
    tools: {
      echo: tool({
        description: "Echo a string back.",
        input: s.object({ text: s.string(), times: s.integer({ minimum: 1 }).optional() }),
        run: ({ text, times }) => text.repeat(times ?? 1),
      }),
      needs_key: tool({
        description: "Fails the way a misconfigured tool should.",
        input: s.object({}),
        run: () => {
          throw new NotConfigured("api_key", { message: "No API key configured." });
        },
      }),
    },
    triggers: {
      on_echo: { label: "Echoed" },
    },
    onConfigChanged: (config, ctx) => {
      seen.push(config);
      if (typeof config.watched === "string") void ctx.setVariable("watched", config.watched);
    },
    onStart: async (ctx) => {
      await ctx.info("started");
    },
    healthCheck: (ctx) => ({ healthy: true, status: `lang=${ctx.language}` }),
  });
  return { app, seen };
}

// ── the harness ──────────────────────────────────────────────────────────────

test("start() runs the daemon's lifecycle in the daemon's order", async () => {
  const { app, seen } = demo();
  const h = await Harness.create(app).withConfig({ watched: "v1" }).withLanguage("ru").start();

  assert.deepEqual(seen, [{ watched: "v1" }], "onConfigChanged must run before onStart");
  assert.equal(h.plugin.language, "ru");
  assert.deepEqual(h.host.logs(), [{ level: "info", message: "started" }]);
  assert.equal(h.host.variable("watched"), "v1");
  assert.deepEqual(await h.healthCheck(), { healthy: true, status: "lang=ru" });
});

test("tools go through the real CallTool handler", async () => {
  const h = await Harness.create(demo().app).start();
  assert.deepEqual(await h.toolNames(), ["echo", "needs_key"]);
  const ok = await h.callTool("echo", { text: "ab", times: 2 });
  assert.deepEqual({ success: ok.success, result: ok.result }, { success: true, result: "abab" });
});

test("a schema violation is an in-band BAD_ARGUMENTS, not a transport error", async () => {
  // In-band matters: the AI loop reads the tool result, and a gRPC status hides
  // the failure from the one reader that could correct it.
  const h = await Harness.create(demo().app).start();
  const res = await h.callTool("echo", { times: 2 });
  assert.equal(res.success, false);
  assert.match(res.error, /BAD_ARGUMENTS/);
  assert.match(res.error, /`text` is required/);
  assert.equal(res.errorDetail.code, "PLUGIN_ERROR_BAD_ARGUMENTS");
});

test("a thrown NotConfigured carries the config field to the UI", async () => {
  const h = await Harness.create(demo().app).start();
  const res = await h.callTool("needs_key", {});
  assert.equal(res.success, false);
  assert.equal(res.errorDetail.configField, "api_key");
  assert.match(res.error, /NOT_CONFIGURED/);
});

test("schema() enforces an object root and assertSchema* work both ways", async () => {
  const h = await Harness.create(demo().app).start();
  const schema = await h.schema("echo");
  assert.equal(schema.type, "object");
  assert.deepEqual(schema.required, ["text"]);
  await h.assertSchemaAccepts("echo", { text: "x" });
  await h.assertSchemaRejects("echo", { text: 1 });
  await assert.rejects(() => h.assertSchemaAccepts("echo", {}), /rejects arguments its type allows/);
  await assert.rejects(() => h.assertSchemaRejects("echo", { text: "x" }), /accepts/);
  await assert.rejects(() => h.schema("nope"), /no tool named "nope"/);
});

test("the recording host records, and can be told to fail", async () => {
  const host = new RecordingHost("demo");
  const h = await Harness.create(demo().app).withHost(host).start();

  await h.plugin.ctx().fireTrigger("on_echo", { text: "hi" });
  assert.deepEqual(host.firedTriggers()[0].payload, { text: "hi" });

  host.failAlways("fireTrigger", new Error("daemon said no"));
  await assert.rejects(() => h.plugin.ctx().fireTrigger("on_echo"), /daemon said no/);
});

test("ctx.getAiSettings() reaches a host that implements it", async () => {
  const host = new RecordingHost("demo");
  host.aiSettings = { provider: "ollama", model: "m", apiBaseUrl: "http://127.0.0.1:1", isLoopback: true };
  const h = await Harness.create(demo().app).withHost(host).start();
  assert.deepEqual(await h.plugin.ctx().getAiSettings(), host.aiSettings);
});

test("ctx.getAiSettings() says plainly when the host predates the call", async () => {
  // `Host.getAiSettings` is optional (the change is additive); the author
  // never writes `?.()`: the context throws instead.
  const host = new RecordingHost("demo");
  host.getAiSettings = undefined;
  const h = await Harness.create(demo().app).withHost(host).start();
  await assert.rejects(() => h.plugin.ctx().getAiSettings(), /does not implement getAiSettings/);
});

test("ctx.getAiSettings() without a host is the usual no-host error", async () => {
  const quiet = plugin({ triggers: { on_echo: { label: "Echoed" } } });
  const h = await Harness.create(quiet).withoutHost().start();
  await assert.rejects(() => h.plugin.ctx().getAiSettings(), /not registered with one/);
});

test("ctx.speak() reaches the recording host, which records the text and answers SPOKEN", async () => {
  const host = new RecordingHost("demo");
  const h = await Harness.create(demo().app).withHost(host).start();
  assert.deepEqual(await h.plugin.ctx().speak("The kettle has boiled."), { outcome: "SPOKEN" });
  await h.plugin.ctx().stopSpeaking();
  assert.deepEqual(host.spoken(), ["The kettle has boiled."]);
  assert.equal(host.stopCount(), 1);
});

test("a NOT_SPOKEN answer surfaces its error to the plugin, and the text is still recorded", async () => {
  const host = new RecordingHost("demo");
  host.speakResult = {
    outcome: "NOT_SPOKEN",
    error: {
      code: "PLUGIN_ERROR_RATE_LIMITED",
      message: "this plugin has used its speaking time",
      hint: "",
      configField: "",
      retryAfterMs: 1500,
      docUrl: "",
    },
  };
  const h = await Harness.create(demo().app).withHost(host).start();
  const said = await h.plugin.ctx().speak("Again.");
  assert.equal(said.outcome, "NOT_SPOKEN");
  assert.equal(said.error.code, "PLUGIN_ERROR_RATE_LIMITED");
  assert.equal(said.error.retryAfterMs, 1500);
  assert.deepEqual(host.spoken(), ["Again."]);
});

test("ctx.getUserIdentity() round-trips what the recording host answers", async () => {
  const host = new RecordingHost("demo");
  host.userIdentity = { installId: "install-x", signedIn: true, authorized: false, accountId: "" };
  const h = await Harness.create(demo().app).withHost(host).start();
  assert.deepEqual(await h.plugin.ctx().getUserIdentity(), host.userIdentity);
});

test("ctx.speak / stopSpeaking / getUserIdentity say plainly when the host predates them", async () => {
  // All three are optional on `Host` (additive); the context throws instead of
  // an author writing `?.()`.
  const host = new RecordingHost("demo");
  host.speak = undefined;
  host.stopSpeaking = undefined;
  host.getUserIdentity = undefined;
  const h = await Harness.create(demo().app).withHost(host).start();
  await assert.rejects(() => h.plugin.ctx().speak("x"), /does not implement speak \(Speak\)/);
  await assert.rejects(() => h.plugin.ctx().stopSpeaking(), /does not implement stopSpeaking/);
  await assert.rejects(() => h.plugin.ctx().getUserIdentity(), /does not implement getUserIdentity/);
});

test("a denied speak grant is a rejection, not an outcome", async () => {
  const host = new RecordingHost("demo");
  host.failAlways("speak", new Error("permission denied: speak"));
  const h = await Harness.create(demo().app).withHost(host).start();
  await assert.rejects(() => h.plugin.ctx().speak("x"), /permission denied: speak/);
  assert.deepEqual(host.spoken(), []);
});

test("ctx.requestSettingsChange() reaches the recording host, which records it and answers APPLIED", async () => {
  const host = new RecordingHost("demo");
  const h = await Harness.create(demo().app).withHost(host).start();
  const asked = await h.plugin.ctx().requestSettingsChange(
    [
      { path: "ai.model", value: "gpt-4.1" },
      { path: "voice.tts_speed", value: 1.2 },
    ],
    "tuned for this model"
  );
  assert.deepEqual(asked, { outcome: "APPLIED", code: "", refusedPath: "" });
  assert.deepEqual(host.settingsChangeRequests(), [
    {
      changes: [
        { path: "ai.model", value: "gpt-4.1" },
        { path: "voice.tts_speed", value: 1.2 },
      ],
      reason: "tuned for this model",
    },
  ]);
});

test("a REFUSED settings answer surfaces its code, path and wait, and the request is still recorded", async () => {
  const host = new RecordingHost("demo");
  host.settingsChangeResult = {
    outcome: "REFUSED",
    code: "rate_limited",
    refusedPath: "ai.model",
    error: {
      code: "PLUGIN_ERROR_RATE_LIMITED",
      message: "this plugin asked too often",
      hint: "",
      configField: "",
      retryAfterMs: 90000,
      docUrl: "",
    },
  };
  const h = await Harness.create(demo().app).withHost(host).start();
  const asked = await h.plugin.ctx().requestSettingsChange([{ path: "ai.model", value: "m" }], "why");
  assert.equal(asked.outcome, "REFUSED");
  assert.equal(asked.code, "rate_limited");
  assert.equal(asked.refusedPath, "ai.model");
  assert.equal(asked.error.retryAfterMs, 90000);
  assert.equal(host.settingsChangeRequests().length, 1);
});

test("the recording host keeps a deep copy of what was asked, as the daemon would read it", async () => {
  const host = new RecordingHost("demo");
  const value = { a: [1, "two"] };
  await host.requestSettingsChange([{ path: "x.obj", value }], "why");
  value.a.push(3);
  assert.deepEqual(host.settingsChangeRequests()[0].changes, [{ path: "x.obj", value: { a: [1, "two"] } }]);
});

test("ctx.proposeCommand() reaches the recording host, which records it and answers SAVED", async () => {
  const host = new RecordingHost("demo");
  const h = await Harness.create(demo().app).withHost(host).start();
  const offered = await h.plugin.ctx().proposeCommand(
    "morning",
    { name: "Good morning", triggers: [{ type: "text", phrases: ["good morning"] }], actions: [] },
    "reads you the news"
  );
  assert.deepEqual(offered, { outcome: "SAVED", enabled: true, code: "" });
  assert.deepEqual(host.commandOffers(), [
    {
      key: "morning",
      commandJson: '{"name":"Good morning","triggers":[{"type":"text","phrases":["good morning"]}],"actions":[]}',
      reason: "reads you the news",
    },
  ]);
});

test("a REFUSED offer surfaces its code and wait, and the offer is still recorded", async () => {
  const host = new RecordingHost("demo");
  host.commandOfferResult = {
    outcome: "REFUSED",
    enabled: false,
    code: "rate_limited",
    error: {
      code: "PLUGIN_ERROR_RATE_LIMITED",
      message: "too many command offers",
      hint: "",
      configField: "",
      retryAfterMs: 120000,
      docUrl: "",
    },
  };
  const h = await Harness.create(demo().app).withHost(host).start();
  const offered = await h.plugin.ctx().proposeCommand("morning", '{"name":"x"}', "why");
  assert.equal(offered.outcome, "REFUSED");
  assert.equal(offered.code, "rate_limited");
  assert.equal(offered.enabled, false);
  assert.equal(offered.error.retryAfterMs, 120000);
  assert.deepEqual(host.commandOffers(), [{ key: "morning", commandJson: '{"name":"x"}', reason: "why" }]);
});

test("ctx.proposeCommand says plainly when the host predates it", async () => {
  const host = new RecordingHost("demo");
  host.proposeCommand = undefined;
  const h = await Harness.create(demo().app).withHost(host).start();
  await assert.rejects(
    () => h.plugin.ctx().proposeCommand("k", { name: "x" }, "why"),
    /does not implement proposeCommand \(ProposeCommand\)/
  );
});

test("a denied propose_commands grant is a rejection, not an outcome", async () => {
  const host = new RecordingHost("demo");
  host.failAlways("proposeCommand", new Error("permission denied: propose_commands"));
  const h = await Harness.create(demo().app).withHost(host).start();
  await assert.rejects(
    () => h.plugin.ctx().proposeCommand("k", { name: "x" }, "why"),
    /permission denied: propose_commands/
  );
  assert.deepEqual(host.commandOffers(), []);
});

test("a command JSON cannot hold is refused before anything is recorded or sent", async () => {
  const host = new RecordingHost("demo");
  for (const command of [
    { name: "x", priority: Number.NaN },
    { name: "x", nested: { n: Number.POSITIVE_INFINITY } },
    { name: "x", tags: ["a", undefined] },
    { name: "x", tags: [() => 1] },
    [{ name: "x" }],
    undefined,
    null,
    42,
  ]) {
    await assert.rejects(
      () => host.proposeCommand("k", command, "why"),
      (e) => e instanceof TypeError && /command/.test(e.message)
    );
  }
  assert.deepEqual(host.commandOffers(), []);
});

test("ctx.requestSettingsChange says plainly when the host predates it", async () => {
  const host = new RecordingHost("demo");
  host.requestSettingsChange = undefined;
  const h = await Harness.create(demo().app).withHost(host).start();
  await assert.rejects(
    () => h.plugin.ctx().requestSettingsChange([{ path: "ai.model", value: "m" }], "why"),
    /does not implement requestSettingsChange \(RequestSettingsChange\)/
  );
});

test("a denied request_settings_change grant is a rejection, not an outcome", async () => {
  const host = new RecordingHost("demo");
  host.failAlways("requestSettingsChange", new Error("permission denied: request_settings_change"));
  const h = await Harness.create(demo().app).withHost(host).start();
  await assert.rejects(
    () => h.plugin.ctx().requestSettingsChange([{ path: "ai.model", value: "m" }], "why"),
    /permission denied: request_settings_change/
  );
  assert.deepEqual(host.settingsChangeRequests(), []);
});

test("a value JSON cannot hold is refused before anything is recorded or sent", async () => {
  const host = new RecordingHost("demo");
  for (const value of [Number.NaN, Number.POSITIVE_INFINITY, undefined, () => 1, { nested: Number.NaN }]) {
    await assert.rejects(
      () => host.requestSettingsChange([{ path: "voice.tts_speed", value }], "why"),
      (e) => e instanceof TypeError && /voice\.tts_speed/.test(e.message)
    );
  }
  assert.deepEqual(host.settingsChangeRequests(), []);
});

test("without a host, a handler that reaches for the daemon says so", async () => {
  // Not a silent no-op: the convenience wrappers on `Plugin` swallow a missing
  // host, and a trigger that did not fire and said nothing is the failure that
  // takes an afternoon to find.
  const quiet = plugin({ triggers: { on_echo: { label: "Echoed" } } });
  const h = await Harness.create(quiet).withoutHost().start();
  await assert.rejects(() => h.plugin.ctx().fireTrigger("on_echo"), /not registered with one/);
});

test("the config fuzz set does not crash a well-behaved plugin", async () => {
  const h = await Harness.create(demo().app).start();
  assert.deepEqual(await h.fuzzConfig(), []);
});

test("the fuzz set catches a plugin that trusts its config's types", async () => {
  // The failure mode this exists for: `config.indent.toFixed()` on a config the
  // user typed as text.
  const brittle = plugin({
    onConfigChanged: (config) => {
      if ("indent" in config) String(config.indent).length && config.indent.toFixed(0);
    },
  });
  const failures = await Harness.create(brittle).start().then((h) => h.fuzzConfig());
  assert.ok(failures.length > 0, "a plugin that calls .toFixed() on a string must be caught");
  assert.ok(failures.some((f) => f.name === "wrong types"));
});

// ── streaming ────────────────────────────────────────────────────────────────

test("the full utterance survives back-pressure at the 500-slot bound", async () => {
  const received = [];
  const app = plugin({
    stt: {
      languages: ["en"],
      async *transcribeStream(audio) {
        for await (const chunk of audio) {
          received.push(chunk.data);
          // A slow provider: yielding to the loop is what lets the inbound
          // queue actually fill, which is the condition under test.
          await new Promise((r) => setImmediate(r));
        }
        yield { text: "done", isFinal: true };
      },
    },
  });

  const chunks = utteranceChunks();
  assert.ok(
    chunks.length > STT_AUDIO_CHANNEL_CAPACITY,
    `the golden utterance must exceed the ${STT_AUDIO_CHANNEL_CAPACITY}-slot bound; it has ${chunks.length}`
  );

  const h = await Harness.create(app).start();
  const run = await h.sttStream(chunks);

  assert.equal(run.status, null);
  assert.deepEqual(run.events, [{ text: "done", isFinal: true, confidence: 1, language: "" }]);
  assert.equal(received.length, chunks.length, "every chunk must reach the plugin");
  assert.equal(
    Buffer.concat(received).length,
    totalBytes(chunks),
    "the audio must arrive whole — a truncating bridge is how streaming STT lost every utterance"
  );
  assert.equal(
    checksum(received.map((data) => ({ data }))),
    checksum(chunks),
    "the audio must arrive in order"
  );
  assert.ok(run.pauses > 0, "back-pressure must have engaged; otherwise the bound is untested");
});

test("one-shot STT buffers the utterance and reads the options off the first chunk", async () => {
  let sawOptions;
  const app = plugin({
    stt: {
      languages: ["en"],
      transcribe: (audio, req, _ctx) => {
        sawOptions = req.options;
        return { text: `${audio.length} bytes at ${req.sampleRate}` };
      },
    },
  });
  const h = await Harness.create(app).start();
  const chunks = utteranceChunks({ seedMs: 200, liveMs: 100 });
  const run = await h.sttStream(chunks, { language: "ru", initialPrompt: "astra" });
  assert.deepEqual(sawOptions, { language: "ru", initialPrompt: "astra" });
  assert.equal(run.events[0].text, `${totalBytes(chunks)} bytes at 16000`);
});

test("AiComplete terminates the stream even when the author forgot to", async () => {
  const app = plugin({
    ai: {
      async *complete() {
        yield "one";
        yield "two";
      },
    },
  });
  const h = await Harness.create(app).start();
  const { chunks } = await h.aiComplete();
  assert.deepEqual(chunks, [{ textDelta: "one" }, { textDelta: "two" }, { done: true }]);
});

test("AiGetModels carries each model's hints, the provider's hints, and absence as absence", async () => {
  let asked = 0;
  const app = plugin({
    ai: {
      async *complete() {},
      // A function of the context, as a provider that fetches its list would write it.
      models: async () => {
        asked += 1;
        return {
          models: [
            {
              id: "vision",
              name: "Vision",
              hints: {
                acceptsImages: true,
                contextWindow: 128000,
                maxOutputTokens: 32768,
                // As written: the daemon reads the words, and `astra-plugin test` names one
                // ("ludicrous") it would ignore.
                reasoningEfforts: ["low", "high", "ludicrous"],
              },
            },
            { id: "text", name: "Text" },
          ],
          defaultModel: "text",
          providerHints: { toolLoading: "all" },
        };
      },
    },
  });
  const h = await Harness.create(app).start();
  const list = await h.aiGetModels();
  assert.equal(asked, 1);
  assert.equal(list.defaultModel, "text");
  assert.deepEqual(list.models[0], {
    id: "vision",
    name: "Vision",
    hints: {
      toolLoading: "",
      acceptsImages: true,
      contextWindow: 128000,
      maxOutputTokens: 32768,
      reasoningEfforts: ["low", "high", "ludicrous"],
    },
  });
  assert.equal(list.models[1].hints, null, "absent = the provider's hints, never an empty message");
  assert.deepEqual(list.providerHints, {
    toolLoading: "all",
    acceptsImages: false,
    contextWindow: 0,
    maxOutputTokens: 0,
    reasoningEfforts: [],
  });

  // A plain list works too, and a provider that states no hints sends none.
  const plain = plugin({
    ai: { async *complete() {}, models: { models: [{ id: "m", name: "M" }] } },
  });
  const p = await Harness.create(plain).start().then((x) => x.aiGetModels());
  assert.deepEqual(p, { models: [{ id: "m", name: "M", hints: null }], defaultModel: "", providerHints: null });
});

test("AiComplete hands the pictures on a message to the provider", async () => {
  let seen;
  const app = plugin({
    ai: {
      async *complete(req) {
        seen = req.messages[0].images;
        yield "ok";
      },
    },
  });
  const h = await Harness.create(app).start();
  await h.aiComplete({
    messages: [
      {
        role: "user",
        content: "what is this?",
        images: [{ mimeType: "image/png", data: Buffer.from([1, 2, 3]), filename: "a.png" }],
      },
    ],
  });
  assert.equal(seen.length, 1);
  assert.equal(seen[0].mimeType, "image/png");
  assert.equal(seen[0].filename, "a.png");
  assert.ok(Buffer.isBuffer(seen[0].data));
  assert.deepEqual([...seen[0].data], [1, 2, 3]);
});

test("an AiComplete failure travels in-band, with the structured detail", async () => {
  const app = plugin({
    ai: {
      // eslint-disable-next-line require-yield
      async *complete() {
        throw new RateLimited({ message: "slow down", retryAfterMs: 3000 });
      },
    },
  });
  const h = await Harness.create(app).start();
  const { chunks, status } = await h.aiComplete();
  assert.equal(status, null, "a rate limit is data the daemon reads, not a transport fault");
  assert.match(chunks[0].error, /RATE_LIMITED/);
  assert.equal(chunks[0].errorDetail.retryAfterMs, 3000);
});

test("an absent hook answers UNIMPLEMENTED, which the daemon reads as absence", async () => {
  const h = await Harness.create(demo().app).start();
  const status = await h.unaryStatus("TtsSynthesize", { text: "hi" });
  assert.equal(status.code, 12, "gRPC UNIMPLEMENTED");
});

test("the object form claims only the hooks the definition supplies", async () => {
  // `Plugin.overrides()` decides two things: whether `SttProcess` streams or
  // buffers, and whether `ai_provider` is registered at all. A wrapper that
  // defined every hook on its prototype would answer yes to both for every
  // plugin — a class-based adapter's easiest and quietest bug.
  const bare = plugin({ tools: {} }).instance;
  const rich = plugin({
    stt: { languages: ["en"], async *transcribeStream() {} },
    ai: { async *complete() {} },
  }).instance;
  const overrides = (p, name) =>
    Object.getPrototypeOf(Object.getPrototypeOf(p)) &&
    p[name] !== Object.getPrototypeOf(Object.getPrototypeOf(p))[name];

  assert.equal(overrides(bare, "sttTranscribeStream"), false);
  assert.equal(overrides(bare, "aiComplete"), false);
  assert.equal(overrides(rich, "sttTranscribeStream"), true);
  assert.equal(overrides(rich, "aiComplete"), true);

  // And the capability list the daemon is told about follows from that.
  const caps = await rich.discoverCapabilities();
  assert.deepEqual([...caps].sort(), ["ai_provider", "stt"]);
  assert.deepEqual(await bare.discoverCapabilities(), []);
});

test("a model list that fails cannot stop the plugin starting", async () => {
  // `models: async (ctx) => fetch(...)` runs before registration, with no config:
  // a throw there used to be an unhandled rejection, and the process exited.
  const failing = async () => {
    throw new Error("401 before the key arrived");
  };
  const provider = plugin({ ai: { models: failing, async *complete() {} } }).instance;
  assert.deepEqual(await provider.discoverCapabilities(), ["ai_provider"]);
  // Without `complete`, a failing list is simply no list — and no capability.
  const listOnly = plugin({ ai: { models: failing } }).instance;
  assert.deepEqual(await listOnly.discoverCapabilities(), []);
});

test("the firehose fixture reaches onConversationEvent", async () => {
  const seen = [];
  const app = plugin({
    client: {},
    events: { onConversation: (id, event) => void seen.push([id, Object.keys(event)[0]]) },
  });
  const h = await Harness.create(app).start();
  for (const { conversationId, event } of firehoseEvents()) {
    await h.conversationEvent(conversationId, event);
  }
  assert.equal(seen.length, 10);
  assert.deepEqual(seen[0], ["conv-1", "userMessage"]);
  assert.deepEqual(seen.at(-1), ["conv-2", "error"]);
});

test("OnActiveTriggers reaches the context, and only for the types it names", async () => {
  // The set exists so a handler can skip expensive work nothing is listening
  // for. Nothing observed it: `handleOnActiveTriggers` writes
  // `this.activeTriggers`, `ctx.activeTriggers` reads it, and no test ran both
  // halves — delete the write and every `ctx.activeTriggers.has(...)` in every
  // TypeScript plugin answers false forever, with the RPC still returning `{}`
  // and conformance still recording OnActiveTriggers as `accepted`.
  //
  // `has("on_y")` is asserted false in the same breath so the test tells
  // "written" apart from "always true".
  const app = plugin({
    tools: {
      listening: tool({
        description: "Report what the daemon says is being listened for.",
        input: s.object({ type: s.string() }),
        run: ({ type }, ctx) => String(ctx.activeTriggers.has(type)),
      }),
    },
    triggers: { on_x: { label: "X" }, on_y: { label: "Y" } },
  });

  const h = await Harness.create(app).start();
  assert.equal((await h.callTool("listening", { type: "on_x" })).result, "false");

  await h.activeTriggers(["on_x"]);
  assert.equal((await h.callTool("listening", { type: "on_x" })).result, "true");
  assert.equal(
    (await h.callTool("listening", { type: "on_y" })).result,
    "false",
    "a type the daemon did not name must not be in the set",
  );

  // And the set is replaced, not accumulated: a command the user deleted stops
  // being listened for.
  await h.activeTriggers(["on_y"]);
  assert.equal((await h.callTool("listening", { type: "on_x" })).result, "false");
  assert.equal((await h.callTool("listening", { type: "on_y" })).result, "true");
});

test("a daemon event is decoded from the daemon's own key names", async () => {
  // Most daemon payloads are `serde_json::to_string(&AstraEvent)` —
  // `astra-core/src/event.rs`, `#[serde(tag = "type", rename_all =
  // "snake_case")]`. `rename_all` renames the *variants*; the fields stay as
  // declared, which is snake_case. The SDK used to `as`-cast this object to a
  // camelCase shape, so `event.commandId` was `undefined` on every event
  // forever and the compiler agreed it was a `string`.
  //
  // The two `command_*` events are NARROWED by the daemon
  // (`plugins::event_view::for_plugin`) and written key by key. `trigger_text`
  // — the phrase the user typed or spoke — is not among those keys any more,
  // and two of the values below depend on WHO is reading: the payloads here are
  // what a plugin that did NOT fire this command receives, so `command_name` is
  // `""` and `fired_by` is null.
  const seen = [];
  class Listener extends Plugin {
    subscribedEvents() {
      return ["command_triggered", "command_completed", "state_changed"];
    }
    async onCommandTriggered(e) {
      seen.push(["triggered", e.commandId, e.commandName, e.triggerType, e.runId, e.firedBy]);
    }
    async onCommandCompleted(e) {
      seen.push(["completed", e.commandId, e.commandName, e.success]);
    }
    async onStateChanged(e) {
      seen.push(["state", e.previous, e.current]);
    }
  }

  const h = await Harness.create(new Listener()).start();
  await h.event("command_triggered", {
    type: "command_triggered",
    command_id: "cmd-1",
    command_name: "",
    trigger_type: "text",
    run_id: "5f0a1c62-0000-0000-0000-000000000001",
    fired_by: null,
  });
  await h.event("command_completed", {
    type: "command_completed",
    command_id: "cmd-1",
    command_name: "",
    success: true,
  });
  await h.event("state_changed", { type: "state_changed", previous: "idle", current: "listening" });

  assert.deepEqual(seen, [
    ["triggered", "cmd-1", "", "text", "5f0a1c62-0000-0000-0000-000000000001", null],
    ["completed", "cmd-1", "", true],
    ["state", "idle", "listening"],
  ]);
});
