// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

/**
 * Base Plugin class — extend this to build an Astra plugin.
 */

import * as grpc from "@grpc/grpc-js";
import { HostClient } from "./host-client.js";
import { EXIT_PROTOCOL_INCOMPATIBLE, ProtocolMismatchError } from "./protocol.js";
import { service } from "./proto-loader.js";
import { addServiceChecked, type HandlerMap } from "./service-contract.js";
import { causeFromCall, withCause } from "./causality.js";
import { invocationFromCall, withInvocation } from "./invocation.js";
import { attachmentsFromCall, withAttachments } from "./attachments.js";
import { assertNoReservedNames } from "./reserved.js";
import { capabilityAuthMode, guardHandlers } from "./capability-auth.js";
import type {
  ToolDef,
  ToolResult,
  VoiceInfo,
  AudioData,
  SttEvent,
  AiModelHints,
  AiModelList,
  ActionResult,
  ActionTypeDef,
  TriggerTypeDef,
  UiContribution,
  WidgetContext,
  UiCallResult,
  FieldDef,
  AiChunk,
  AiCompleteRequest,
  AudioChunk,
  SttLoadStatus,
  SttOptions,
  StateChangedEvent,
  CommandTriggeredEvent,
  CommandCompletedEvent,
  WebSearchFreshness,
  WebSearchHit,
  WebSearchRequest,
  WebSearchResponse,
  ImageModelList,
  ImageRequest,
  ImageResponse,
} from "./types.js";
import { ImageGeneration, WebSearch } from "./types.js";
import {
  MusicPublisher,
  musicControlFromWire,
  musicItemWire,
  musicPlayFromWire,
  musicQueueFromWire,
  musicRefusalWire,
  musicSearchFromWire,
  MusicRefusal,
  type MusicControlRequest,
  type MusicItem,
  type MusicPlayRequest,
  type MusicPlayed,
  type MusicQueue,
  type MusicQueueRequest,
  type MusicSearchRequest,
} from "./music.js";
import { NativeWidgetPublisher, widgetActionFromWire, type WidgetAction } from "./native-widget.js";
import { PluginError } from "./errors.js";
import { PLUGIN_MAX_MESSAGE_BYTES, STT_AUDIO_CHANNEL_CAPACITY } from "./generated/limits.js";
import { DaemonClient } from "./daemon-client.js";
import type { Host } from "./host.js";
import { PluginContextImpl, type PluginContext } from "./context.js";
import { I18n } from "./i18n.js";
import { installConsoleBridge, installFatalHandlers } from "./logging.js";

const WEB_SEARCH_FRESHNESS: readonly WebSearchFreshness[] = ["", "day", "week", "month", "year"];

/** The wire request (camelCase, as protobufjs loads it) as the SDK's type. */
function webSearchRequestFromWire(wire: Record<string, unknown>): WebSearchRequest {
  const str = (v: unknown) => (typeof v === "string" ? v.trim() : "");
  const freshness = str(wire.freshness) as WebSearchFreshness;
  const count = Number(wire.count ?? 0);
  return {
    query: typeof wire.query === "string" ? wire.query : "",
    // The daemon sends 1..=10. A zero still asks for one hit.
    count: Math.max(1, Math.min(Number.isFinite(count) ? Math.trunc(count) : 1, WebSearch.MAX_COUNT)),
    freshness: WEB_SEARCH_FRESHNESS.includes(freshness) ? freshness : "",
    country: str(wire.country),
    language: str(wire.language),
  };
}

/** A hook's answer as the wire response, with at most `count` hits. */
function webSearchResponseToWire(
  answer: WebSearchResponse | WebSearchHit[],
  count: number
): Record<string, unknown> {
  const response: WebSearchResponse = Array.isArray(answer) ? { hits: answer } : (answer ?? {});
  if (response.errorCode) {
    return {
      hits: [],
      errorCode: response.errorCode,
      errorMessage: response.errorMessage ?? "",
      retryAfterSecs: Math.max(0, Math.trunc(response.retryAfterSecs ?? 0)),
    };
  }
  return {
    hits: (response.hits ?? []).slice(0, count).map((h) => ({
      title: h.title ?? "",
      url: h.url ?? "",
      snippet: h.snippet ?? "",
      published: h.published ?? "",
    })),
    errorCode: "",
    errorMessage: "",
    retryAfterSecs: 0,
  };
}

/** The wire request (camelCase, as protobufjs loads it) as the SDK's type. */
function imageRequestFromWire(wire: Record<string, any>): ImageRequest {
  const str = (v: unknown) => (typeof v === "string" ? v.trim() : "");
  return {
    prompt: typeof wire.prompt === "string" ? wire.prompt : "",
    aspectRatio: str(wire.aspectRatio),
    model: str(wire.model),
    inputImages: (wire.inputImages ?? []).map((i: any) => ({
      mimeType: i.mimeType ?? "",
      data: Buffer.isBuffer(i.data) ? i.data : Buffer.from(i.data ?? []),
      filename: i.filename ?? "",
    })),
  };
}

/**
 * A hook's answer as the wire response: exactly one picture, or the refusal
 * and none. An answer that is neither — `undefined`, an empty picture — is a
 * plugin bug and throws, which the daemon reads as a failing plugin rather than
 * as a deliberate refusal.
 */
function imageResponseToWire(answer: ImageResponse | Buffer | Uint8Array): Record<string, unknown> {
  const response: ImageResponse =
    answer instanceof Uint8Array ? ImageGeneration.drawn(answer) : (answer ?? {});
  if (response.errorCode) {
    return {
      images: [],
      caption: "",
      errorCode: response.errorCode,
      errorMessage: response.errorMessage ?? "",
      retryAfterSecs: Math.max(0, Math.trunc(response.retryAfterSecs ?? 0)),
    };
  }
  if (!response.data || response.data.length === 0) {
    throw new TypeError(
      "imageGenerate answered neither a picture nor a refusal; return ImageGeneration.drawn(bytes) or ImageGeneration.refuse(code, message)"
    );
  }
  const data = Buffer.from(response.data);
  return {
    images: [{ mimeType: response.mimeType || ImageGeneration.mimeTypeOf(data), data, filename: "" }],
    caption: response.caption ?? "",
    errorCode: "",
    errorMessage: "",
    retryAfterSecs: 0,
  };
}

function imageModelListWire(list: ImageModelList) {
  return {
    models: (list?.models ?? []).map((m) => ({
      id: m.id,
      name: m.name ?? "",
      acceptsInputImages: m.acceptsInputImages === true,
    })),
    defaultModel: list?.defaultModel ?? "",
  };
}

/**
 * The daemon's word for "this plugin does not have that hook".
 *
 * `optional_hook` on the daemon side reads `UNIMPLEMENTED` as absence, not as a
 * fault, and that equivalence is the protocol's forward-compat contract. Every
 * un-overridden hook below throws this, so "not implemented" is one sentence in
 * one place rather than a shape each handler invents.
 */
export class HookUnimplemented extends Error {
  constructor(message: string) {
    super(message);
    this.name = "HookUnimplemented";
  }
}

// ── wire projections ─────────────────────────────────────────────────────────
//
// The descriptor is loaded with `keepCase: false`, so every wire field is
// lowerCamelCase (`config_fields` -> `configFields`). A snake_case key is
// dropped by protobufjs without a word, which is how three handlers once sent
// the daemon empty lists. The functions below are the only place the SDK
// spells a wire field name for the §5.4 hooks.

function sttEventWire(ev: SttEvent) {
  return {
    text: ev.text,
    isFinal: ev.isFinal ?? true,
    confidence: ev.confidence ?? 1.0,
    language: ev.language ?? "",
  };
}

function audioChunkWire(chunk: AudioChunk) {
  return {
    data: chunk.data,
    isLast: chunk.isLast ?? false,
    sampleRate: chunk.sampleRate ?? 0,
  };
}

/** One model hint as the wire spells it; a `toolLoading` the SDK does not know is sent as `""`. */
function aiModelHintsWire(hints: AiModelHints) {
  return {
    toolLoading: hints.toolLoading === "all" ? "all" : "",
    acceptsImages: !!hints.acceptsImages,
    contextWindow: uint32OrUnknown(hints.contextWindow),
    maxOutputTokens: uint32OrUnknown(hints.maxOutputTokens),
    // As written: the daemon reads the words, and `astra-plugin test` names one it
    // would ignore. Dropping it here would hide it from both.
    reasoningEfforts: words(hints.reasoningEfforts),
  };
}

/** A list of strings; a lone string (from untyped JavaScript) is one word, not its letters. */
function words(value: unknown): string[] {
  if (value === undefined || value === null || value === "") return [];
  return Array.isArray(value) ? value.map(String) : [String(value)];
}

/** A uint32 on the wire: anything protobufjs could not encode is "unknown" (0). */
function uint32OrUnknown(value: number | undefined): number {
  const n = Number(value ?? 0);
  return Number.isFinite(n) ? Math.max(0, Math.min(0xffffffff, Math.trunc(n))) : 0;
}

/**
 * `aiGetModels`' answer as the wire's `PluginAiModelsResponse`. A model without
 * `hints` leaves the field unset — "absent = the provider's" is the proto's
 * rule, and an empty message would instead say "Astra decides" for that model.
 */
function aiModelListWire(list: AiModelList) {
  return {
    models: (list.models ?? []).map((m) => ({
      id: m.id,
      name: m.name,
      hints: m.hints ? aiModelHintsWire(m.hints) : null,
    })),
    defaultModel: list.defaultModel ?? "",
    providerHints: list.providerHints ? aiModelHintsWire(list.providerHints) : null,
  };
}

/**
 * The options every capability server is built with: it receives messages up
 * to `PLUGIN_MAX_MESSAGE_BYTES` (64 MiB), where grpc-js's default is 4 MiB.
 * An `AiComplete` request to a model whose hints say `acceptsImages` carries up
 * to 20 MiB of pictures.
 */
function capabilityServerOptions(): grpc.ServerOptions {
  return { "grpc.max_receive_message_length": PLUGIN_MAX_MESSAGE_BYTES };
}

/**
 * One `AiChunk` as the `oneof` it really is.
 *
 * A chunk that sets two things is a chunk the daemon reads one of, so the
 * precedence is fixed here (error, tool call, thinking, done, text) rather than
 * left to protobufjs' last-write-wins over the object's key order.
 */
function aiChunkWire(chunk: AiChunk) {
  if (chunk.error) return { error: chunk.error };
  if (chunk.toolCall) return { toolCall: chunk.toolCall };
  if (chunk.thinking) return { thinkingDelta: chunk.thinking };
  if (chunk.done) return { done: true };
  return { textDelta: chunk.text ?? "" };
}

function aiRequestFromWire(request: any): AiCompleteRequest {
  return {
    messages: (request.messages ?? []).map((m: any) => ({
      role: m.role ?? "",
      content: m.content ?? "",
      toolCallId: m.toolCallId ?? "",
      toolCalls: m.toolCalls ?? [],
      images: (m.images ?? []).map((i: any) => ({
        mimeType: i.mimeType ?? "",
        data: Buffer.isBuffer(i.data) ? i.data : Buffer.from(i.data ?? []),
        filename: i.filename ?? "",
      })),
    })),
    tools: request.tools ?? [],
    systemPrompt: request.systemPrompt ?? "",
    temperature: request.temperature ?? 0,
    maxTokens: request.maxTokens ?? 0,
    model: request.model ?? "",
    reasoningEffort: request.reasoningEffort ?? "",
    showReasoning: !!request.showReasoning,
  };
}

export abstract class Plugin {
  /**
   * The daemon, once registered.
   *
   * Typed as the `Host` interface rather than as `HostClient`: that is the seam
   * the level-1 test harness installs `RecordingHost` through, and the reason
   * nothing in the SDK constructs a `HostClient` except `run()`.
   */
  host: Host | null = null;

  /** Full daemon API client. Only available if `isClient()` returns true. */
  daemon: DaemonClient | null = null;

  /** Current plugin config (populated after registration). */
  config: Record<string, unknown> = {};

  /** Current daemon UI language (e.g. "en", "ru", "uk"). */
  get language(): string {
    return this._language;
  }
  set language(value: string) {
    // Setting it moves `i18n` too, if anything has asked for it yet, so that
    // the runtime plane follows the user's language whether or not the author
    // has implemented `onLanguageChanged`. That hook stays advisory: an
    // optional override an author has to write is not a mechanism a user's
    // language can depend on.
    this._language = value;
    if (this._i18n !== null) this._i18n.setLanguage(value);
  }
  private _language = "en";

  /**
   * This plugin's translations, for the **runtime** plane.
   *
   * Loaded from `locales/` on first use — see {@link I18n.discover} for where
   * it looks — and kept on this plugin's current language from then on. Lazy
   * because most plugins ship no locale files and would otherwise pay a
   * `readdirSync` on every start for nothing.
   *
   * For anything the DAEMON renders (action labels, config-field titles,
   * `[ui]` labels) use `key()` instead.
   */
  get i18n(): I18n {
    if (this._i18n === null) {
      this._i18n = I18n.discover();
      this._i18n.setLanguage(this._language);
    }
    return this._i18n;
  }
  private _i18n: I18n | null = null;

  /** Set of active trigger types (auto-updated by daemon). */
  activeTriggers: Set<string> = new Set();

  /**
   * What a `music_provider` plugin reports — `this.music.publish(services,
   * sessions)`. See `music.ts`.
   */
  music: MusicPublisher = new MusicPublisher();

  /**
   * What a `native_widgets` plugin draws on Astra's taskbar and island —
   * `this.nativeWidgets.publish([new Widget("timer").barM(tree)])`, the WHOLE
   * set every time. See `native-widget.ts`.
   */
  nativeWidgets: NativeWidgetPublisher = new NativeWidgetPublisher();

  /** This plugin's id, as the daemon spawned it. `""` until `run()` parses argv. */
  pluginId: string = "";

  /** @internal The folder a harness gives this plugin as `ctx().dataDir()`. */
  testDataDir?: string;

  private server: grpc.Server | null = null;
  /** Set by `stopServing`; stops the two reconnect loops from resurrecting. */
  private stopped = false;
  private readyResolve: (() => void) | null = null;
  private readyReject: ((reason: unknown) => void) | null = null;

  /**
   * Settles when `run()` has registered and finished the start lifecycle.
   *
   * @internal The level-2 harness needs it: `Register` returns before the
   * plugin has applied the config and language from the response, so a test
   * that asserted on `plugin.config` right after registration was reading a
   * value that had not arrived yet. Racy assertions are worse than absent ones.
   */
  readonly ready: Promise<void> = new Promise<void>((resolve, reject) => {
    this.readyResolve = resolve;
    this.readyReject = reject;
  });
  private readonly context: PluginContext = new PluginContextImpl(this);

  /**
   * The handle handlers are given.
   *
   * One object for the lifetime of the plugin, reading through to the live
   * config/language/host — so a background task may capture it once at
   * `onStart` and still see the current config an hour later.
   */
  ctx(): PluginContext {
    return this.context;
  }

  /**
   * How this plugin stops. `process.exit`, and one seam for the tests.
   *
   * @internal `MockDaemon` replaces it, because a level-2 test drives a real
   * plugin in the test runner's own process and `Shutdown`'s
   * `setTimeout(process.exit, 100)` would otherwise end the run — silently, and
   * with the exit code of a plugin rather than of a test suite.
   */
  exitProcess(code: number): void {
    process.exit(code);
  }

  /**
   * Stop serving and release every socket, without exiting the process.
   *
   * @internal The level-2 harness runs a real plugin inside the test runner, so
   * something has to hand back the capability server's listener, the host
   * channel and the reconnect timers. A plugin normally does this by exiting;
   * a test process that did the same would report the plugin's exit code as
   * the suite's.
   */
  async stopServing(): Promise<void> {
    this.stopped = true;
    this.host?.close();
    this.daemon?.close();
    const server = this.server;
    this.server = null;
    if (!server) return;
    // `forceShutdown`, not `tryShutdown`: a plugin under test may have a bidi
    // stream still open, and `tryShutdown` waits for it — which is a hung test
    // run rather than a failed one.
    server.forceShutdown();
  }

  /** Parse CLI args, start gRPC server, register, serve until shutdown. */
  run(): void {
    // Nobody awaits `ready` in production, and an unawaited rejected promise is
    // a process-killing unhandled rejection. This marks it handled without
    // taking the rejection away from a harness that does await it.
    void this.ready.catch(() => undefined);
    const args = this.parseArgs();
    this.pluginId = args.pluginId;

    // A crash must be a log line and a non-zero exit, not a silent process
    // death: Node's default for an unhandled rejection is to print to stderr
    // that nobody is reading and exit 1 with no plugin-side record at all.
    installFatalHandlers(() => this.host);

    // The descriptor is checked against the protocol's `reserved` declarations
    // BEFORE the server binds. TypeScript answers a missing descriptor entry
    // with `undefined`, which is how three handlers were registered against a
    // stale descriptor and dropped for a whole release; a revived reserved
    // field is the same class of drift arriving from the other direction.
    assertNoReservedNames();

    // Receives up to PLUGIN_MAX_MESSAGE_BYTES (64 MiB), not grpc-js's 4 MiB
    // default: an `AiComplete` request to a model whose hints say
    // `acceptsImages` carries up to 20 MiB of pictures, and the default would
    // refuse the very request the hint asked for, RESOURCE_EXHAUSTED, before
    // any hook ran.
    const server = new grpc.Server(capabilityServerOptions());
    this.server = server;

    // SECURITY: the capability server is the daemon's way into this plugin's
    // tools, config and shutdown, and loopback separates it from nothing — any
    // process of the same user can dial the port. The guard demands the daemon
    // hand back the spawn-time `--auth-token`, which only it and this process
    // know. Staged; see `capability-auth.ts`.
    const mode = capabilityAuthMode();
    if (!args.authToken || mode === "off") {
      console.warn(
        "Capability server is unauthenticated — any local process can call this plugin. " +
          "(No --auth-token was passed, or the check is switched off.)"
      );
    }

    // Every `PluginCapabilityService` method must have a handler and every
    // handler must name a real method — `addServiceChecked` throws a
    // `ProtoContractError` here rather than letting grpc-js drop a misspelled
    // handler or answer a missing one with UNIMPLEMENTED at runtime. The guard
    // wraps handlers, never adds or removes keys, so it runs before the check
    // and the check still sees the real handler map.
    addServiceChecked(
      server,
      "PluginCapabilityService",
      service("PluginCapabilityService").service,
      guardHandlers(this.capabilityHandlers(), args.authToken, mode)
    );

    // Bind to random port
    server.bindAsync(
      "127.0.0.1:0",
      grpc.ServerCredentials.createInsecure(),
      async (err, port) => {
        if (err) {
          console.error("Failed to bind:", err);
          this.exitProcess(1);
          return;
        }

        console.log(`Plugin gRPC server listening on port ${port}`);

        const capabilities = await this.discoverCapabilities();
        console.log(`Registering with capabilities: ${capabilities.join(", ")}`);

        try {
          // `HostClient.register` performs the one unauthenticated bootstrap
          // call and hands back a client already carrying `x-session-token`.
          const { host, response } = await HostClient.register({
            daemonAddr: args.daemonAddr,
            pluginId: args.pluginId,
            port,
            capabilities,
            authToken: args.authToken,
            maxTokensZeroIsDefault: this.aiMaxTokensZeroIsDefault() === true,
          });
          this.host = host;

          // From here on `console.*` is also a `PluginLog`, so an author who
          // never calls `ctx.info` still shows up in the daemon's log pane —
          // which is the only place a user can see why a plugin misbehaved.
          // Installed after registration, deliberately: before it there is no
          // host to log to, and the daemon reads this process's first line of
          // stdout as the readiness signal.
          installConsoleBridge(() => this.host);

          // …and the registration line goes through it, so this plugin makes at
          // least one authenticated host call on every start rather than only
          // when the author happens to log something. `astra-plugin test`
          // asserts that a plugin talked to the daemon at all, precisely so a
          // host client that stopped sending `x-session-token` cannot pass
          // conformance while every inbound hook still answers.
          console.log(
            `Registered successfully. Daemon version: ${response.daemonVersion}`
          );

          // The daemon issues a session token to EVERY plugin (it gates the host
          // RPCs, not just the daemon API), so the token alone no longer means
          // "client capability" — gate on `isClient()` instead. Attach to the chat
          // firehose so `onConversationEvent` receives every chat event across
          // every conversation.
          if (this.isClient()) {
            this.daemon = new DaemonClient(args.daemonAddr, response.clientSessionToken);
            await this.daemon.connect();
            await this.onDaemonClientReady(this.daemon);
            this.startChatFirehose();
            console.log("DaemonClient connected (plugin has client capability)");
          }

          // Lifecycle:
          //   bind → register → ctx → onConfigChanged → onLanguageChanged
          //   → onStart → serve
          // Config first because `onLanguageChanged` and `onStart` are both
          // entitled to read it; `onStart` last because it is the hook that may
          // open sockets and spawn timers, and it must not do that against a
          // half-initialised plugin.
          //
          // This used to say "the order all three SDKs use". It is the order
          // the Rust runner uses (runner.rs, `# Startup order`). The Python
          // SDK runs language BEFORE config, and has since it was written — so
          // the sentence was a claim about another repository's file that
          // nothing compared, and it was wrong. Neither ordering is a protocol
          // requirement; a plugin that depends on which of the two hooks runs
          // first is depending on something no SDK promises.
          if (response.configJson) {
            try {
              this.config = JSON.parse(response.configJson);
            } catch {
              this.config = {};
            }
            await this.onConfigChanged(this.config);
          }

          if (response.language) {
            this.language = response.language;
            await this.onLanguageChanged(response.language);
          }

          await this.onStart(this.ctx());

          // Start event subscription
          this.readyResolve?.();
          const eventTypes = this.subscribedEvents();
          if (eventTypes.length > 0) {
            const excludeSource = this.sourceId();
            console.log(`Subscribing to events: ${eventTypes.join(", ")}${excludeSource ? ` (exclude: ${excludeSource})` : ""}`);
            this.startEventLoop(eventTypes, excludeSource);
          }
        } catch (e: any) {
          // A protocol mismatch is not a fault to retry or a stack to read. It
          // is one fact with one fix, and it gets EX_CONFIG so the daemon's log
          // of the exit code says "this machine is misconfigured" rather than
          // "the plugin crashed".
          this.readyReject?.(e);
          if (e instanceof ProtocolMismatchError) {
            console.error(e.message);
            this.exitProcess(EXIT_PROTOCOL_INCOMPATIBLE);
            return;
          }
          console.error("Registration failed:", e.message);
          this.exitProcess(1);
        }
      }
    );

    // Graceful shutdown
    const shutdown = () => {
      console.log("Shutting down...");
      this.onShutdown().then(() => {
        server.tryShutdown(() => this.exitProcess(0));
      });
    };
    process.on("SIGINT", shutdown);
    process.on("SIGTERM", shutdown);
  }

  // ── Lifecycle ──

  /**
   * Called once, after registration and after the first config and language
   * have been delivered, before the plugin starts serving.
   *
   * This is where to open a connection, start a poller or seed a cache: `ctx`
   * is live and `this.config` is populated, which is not true in the
   * constructor. Throwing here fails the start loudly instead of leaving a
   * plugin that registered and does nothing.
   */
  async onStart(_ctx: PluginContext): Promise<void> {}

  // ── Client capability ──

  /** Override to return true if this plugin acts as a full daemon client. */
  isClient(): boolean {
    return false;
  }

  /** Called after registration with a DaemonClient (client plugins only). */
  async onDaemonClientReady(_client: DaemonClient): Promise<void> {}

  // ── Capability methods (override in subclass) ──

  async listTools(): Promise<ToolDef[]> {
    return [];
  }
  async callTool(_name: string, _argumentsJson: string): Promise<ToolResult> {
    return { success: false, error: "Not implemented", result: "" };
  }
  async ttsSynthesize(
    _text: string,
    _voiceId: string,
    _speed: number,
    _pitch: number
  ): Promise<AudioData> {
    throw new HookUnimplemented("TTS not implemented");
  }
  async ttsListVoices(): Promise<VoiceInfo[]> {
    return [];
  }
  async sttGetLanguages(): Promise<string[]> {
    return [];
  }
  /** Declare TTS settings the daemon should render on the Voice page.
   *
   * Each `FieldDef` becomes one input rendered by the daemon's generic
   * `DynamicField` component — no per-plugin frontend code. Use the
   * exported `fields` builder (`fields.text(...).withDefault(...)`) for
   * ergonomics. Return `[]` (the default) if the TTS provider has no
   * extra settings. */
  async ttsConfigFields(): Promise<FieldDef[]> {
    return [];
  }
  /** Declare STT settings; same contract as `ttsConfigFields`. */
  async sttConfigFields(): Promise<FieldDef[]> {
    return [];
  }
  /** Transcribe a complete utterance to text (non-streaming). The SDK
   * accumulates every audio chunk the daemon streams over `SttProcess` and
   * calls this once the stream ends. `options` carries the per-utterance
   * language hint and wake-word bias the daemon put on the first chunk.
   * Override for an STT plugin. */
  async sttTranscribe(
    _audio: Buffer,
    _sampleRate: number,
    _options?: SttOptions
  ): Promise<SttEvent> {
    throw new HookUnimplemented("STT not implemented");
  }

  /**
   * Transcribe live, emitting partial results as the audio arrives.
   *
   * The streaming half of `SttProcess`, as an async generator — which is what a
   * TypeScript author reaches for and what `for await` consumes. Implementing
   * it takes precedence over `sttTranscribe`, which the SDK otherwise emulates
   * by buffering the whole utterance.
   *
   * ```typescript
   * async *sttTranscribeStream(audio: AsyncIterable<AudioChunk>) {
   *   for await (const chunk of audio) {
   *     const partial = this.decoder.feed(chunk.data);
   *     if (partial) yield { text: partial, isFinal: false };
   *   }
   *   yield { text: this.decoder.finish(), isFinal: true };
   * }
   * ```
   *
   * Back-pressure is real: the SDK holds at most
   * `limits.STT_AUDIO_CHANNEL_CAPACITY` chunks, the same bound the daemon's
   * half of the bridge uses, and pauses the gRPC stream past that.
   */
  sttTranscribeStream(
    _audio: AsyncIterable<AudioChunk>,
    _options?: SttOptions
  ): AsyncIterable<SttEvent> {
    throw new HookUnimplemented("streaming STT not implemented");
  }

  // ── STT model lifecycle ──
  //
  // Optional in the strong sense: the daemon routes all three through
  // `optional_hook`, so a plugin that manages its own models simply does not
  // override them and the daemon behaves as it did before the hooks existed.
  // Implementing them is what makes idle-unload actually free VRAM.

  /** Load the recognizer model. `modelPath` is resolved by the daemon out of
   * its own catalog — a plugin that ships its own models ignores it. `useGpu`
   * is false on the daemon's degraded retry after a GPU load failed. */
  async sttLoad(_modelPath: string, _useGpu: boolean): Promise<void> {
    throw new HookUnimplemented("this plugin has no explicit STT model lifecycle");
  }

  /** Drop the recognizer model and free its memory. */
  async sttUnload(): Promise<void> {
    throw new HookUnimplemented("this plugin has no explicit STT model lifecycle");
  }

  /** Report whether the model is resident, so idle-unload can work. */
  async sttLoadState(): Promise<SttLoadStatus> {
    throw new HookUnimplemented("this plugin has no explicit STT model lifecycle");
  }

  /**
   * Synthesize as a chunk stream, for first-audio latency.
   *
   * An async generator: yield `AudioChunk`s (or bare `Buffer`s) as fast as the
   * engine produces them, and set `sampleRate` on the first. The SDK marks the
   * last chunk for you.
   *
   * NOTE: no daemon call site exists for `TtsSynthesizeStream` yet — the rpc is
   * declared and unrouted (`spec/hooks.yaml`). Implementing it costs nothing and
   * is what the three SDKs agreeing looks like, but do not expect it to be
   * exercised until the daemon's voice pipeline calls it.
   */
  ttsSynthesizeStream(
    _text: string,
    _voiceId: string,
    _speed: number,
    _pitch: number
  ): AsyncIterable<AudioChunk | Buffer> {
    throw new HookUnimplemented("streaming TTS not implemented");
  }

  /**
   * Activate a licensed voice with a one-time content-encryption key.
   *
   * `cek` is a raw secret: seal it under a machine-bound key, never write it out
   * in the clear, never log it. Most TTS plugins have no protected voice and
   * should not override this.
   *
   * Unlike the other optional hooks the daemon does NOT read a failure here as
   * "hook absent" — it propagates and the activation fails. Throw only when
   * activation really did not happen.
   */
  async ttsActivate(_cek: Buffer, _voiceId: string): Promise<void> {
    throw new HookUnimplemented("this plugin has no protected voice to activate");
  }

  /**
   * Stream a model completion. The whole of the `ai_provider` capability.
   *
   * An async generator: yield `AiChunk`s, or bare strings for plain text
   * deltas. The SDK appends the terminating `done` chunk when the generator
   * returns, so the last thing you yield can be content.
   *
   * ```typescript
   * async *aiComplete(req: AiCompleteRequest) {
   *   for await (const token of this.client.stream(req.messages, req.model)) {
   *     yield token;                              // a text delta
   *   }
   *   yield { toolCall: { id: "1", name: "get_time", argumentsJson: "{}" } };
   * }
   * ```
   *
   * `req.maxTokens` is the person's own limit, else 4096 — or `0` once
   * `aiMaxTokensZeroIsDefault()` answers `true`. `0` means "use your provider's
   * default limit": leave the field out upstream, never send `0`.
   */
  aiComplete(_request: AiCompleteRequest): AsyncIterable<AiChunk | string> {
    throw new HookUnimplemented("this plugin is not an AI provider");
  }

  /**
   * Whether `aiComplete` reads `request.maxTokens === 0` as "use my provider's
   * default limit" and leaves the field out upstream. Return `true` only once
   * it does:
   *
   * ```typescript
   * const body = { model: req.model, messages, ...(req.maxTokens > 0 ? { max_tokens: req.maxTokens } : {}) };
   * ```
   *
   * Sent once, at registration. With it, a request for which the person set no
   * limit arrives with `maxTokens` 0 and the reply can be as long as the model
   * allows — a whole file written through a tool call is not cut at 4096
   * tokens. Without it (`false`, the default) such a request arrives with 4096,
   * as before. The SDK never answers `true` for you: a plugin that forwards
   * `maxTokens` as it is would send 0 upstream, and an OpenAI-style API answers
   * that with a 400. An Astra that predates this ignores it and sends 4096.
   */
  aiMaxTokensZeroIsDefault(): boolean {
    return false;
  }

  /**
   * Answer one web search. The whole of the `web_search` capability.
   *
   * The user picks this plugin as the provider for the assistant's
   * `web_search` tool. The daemon owns everything around the call — the
   * provider chain and its fallback, the cache, and the fence that marks
   * results as untrusted text for the model — so this hook answers ONE query
   * and does none of that itself.
   *
   * ```typescript
   * async webSearch(req: WebSearchRequest) {
   *   if (!this.apiKey) return WebSearch.refuse("not_configured", "no API key is set");
   *   const rows = await this.client.search(req.query, req.count);
   *   return rows.map((r) => ({ title: r.title, url: r.url, snippet: r.text }));
   * }
   * ```
   *
   * Return a `WebSearchResponse` or a bare `WebSearchHit[]` (the search ran).
   * A refusal you mean is `WebSearch.refuse(code, message)`, an answer the
   * daemon acts on; throwing reports the plugin as failing. Keep any API key
   * in the plugin's own `[config]`, where the user sets it on the Plugins page.
   */
  async webSearch(_request: WebSearchRequest): Promise<WebSearchResponse | WebSearchHit[]> {
    throw new HookUnimplemented("this plugin is not a web search provider");
  }

  /**
   * Draw ONE picture. The whole of the `image_provider` capability.
   *
   * Astra asks when the person chose this plugin as the image provider for the
   * assistant's `generate_image` tool, and first — before the person's own
   * image provider — while this plugin is the chat's AI provider; only in a
   * daemon built with `plugin-provider-slots`. The daemon saves and shows the
   * picture, and checks it by its bytes: PNG, JPEG or WEBP.
   *
   * ```typescript
   * async imageGenerate(req: ImageRequest) {
   *   if (!this.apiKey) return ImageGeneration.refuse("not_configured", "no API key is set");
   *   const png = await this.client.draw(req.prompt, req.aspectRatio);
   *   return ImageGeneration.drawn(png);
   * }
   * ```
   *
   * Return an `ImageResponse`, or the picture's bytes. A refusal you mean is
   * `ImageGeneration.refuse(code, message)`, an answer the daemon acts on:
   * `refused` (the prompt was declined) ends the call, the other codes let the
   * daemon try the person's own image provider. Throwing reports the plugin as
   * failing.
   */
  async imageGenerate(_request: ImageRequest): Promise<ImageResponse | Buffer | Uint8Array> {
    throw new HookUnimplemented("this plugin is not an image provider");
  }

  /**
   * The image models this provider offers — what Astra's image-model picker
   * lists. Optional.
   *
   * The model the person picks arrives on `ImageRequest.model`. A model marked
   * `acceptsInputImages` is the only kind the daemon sends pictures to edit; a
   * provider that does not override this (UNIMPLEMENTED, "no list") is never
   * sent one.
   */
  async imageGetModels(): Promise<ImageModelList> {
    throw new HookUnimplemented("this plugin lists no image models");
  }

  // ── music_provider ──
  //
  // Reporting is `this.music.publish(...)`; these four answer. `throw new
  // MusicRefusal(code, message)` is a refusal the daemon shows the person; any
  // other throw reports the plugin as failing.

  /** Carry out one verb on one of your sessions (`request.action`). */
  async musicControl(_request: MusicControlRequest): Promise<void> {
    throw new HookUnimplemented("this plugin is not a music provider");
  }

  /** A session's queue around the playing item. */
  async musicGetQueue(_request: MusicQueueRequest): Promise<MusicQueue | MusicItem[]> {
    throw new HookUnimplemented("this plugin does not share a queue");
  }

  /** Search a catalogue; each item's `itemRef` comes back in `musicPlay`. */
  async musicSearch(_request: MusicSearchRequest): Promise<MusicItem[]> {
    throw new HookUnimplemented("this plugin cannot search");
  }

  /** Start — or queue next / at the end — an item or the first match. */
  async musicPlay(_request: MusicPlayRequest): Promise<MusicPlayed | MusicItem | null> {
    throw new HookUnimplemented("this plugin cannot start playback");
  }

  // ── native_widgets ──
  //
  // Drawing is `this.nativeWidgets.publish(...)`; this hook answers.

  /**
   * A click (`action.value` absent) or a wheel turn on one of your widgets: the
   * `onClick` / `onWheel` name you gave. Usually: change your state and publish
   * the widgets again. `"flyout"` never arrives — Astra opens the flyout itself.
   */
  async nativeWidgetAction(_action: WidgetAction): Promise<void> {
    throw new HookUnimplemented("this plugin's widgets take no actions");
  }

  /**
   * The models this provider can run — what Astra's model picker offers.
   *
   * Astra asks when the plugin starts, with its other definitions, and again
   * whenever the AI page refreshes its lists. The model the person picks
   * arrives on `AiCompleteRequest.model`, and an empty `model` there means
   * `defaultModel` (absent = the first in `models`). An empty list is "no
   * list": the picker then takes a typed model id.
   *
   * A model can say how it wants to be driven (`hints`); one without takes
   * `providerHints`. Hints change only Astra's turns on that model, and only in
   * a daemon built with `plugin-provider-slots`.
   *
   * ```typescript
   * async aiGetModels() {
   *   return {
   *     models: [
   *       { id: "vision-1", name: "Vision 1", hints: { acceptsImages: true, contextWindow: 128000 } },
   *       { id: "fast-1", name: "Fast 1" },
   *     ],
   *     defaultModel: "fast-1",
   *     providerHints: { toolLoading: "all" as const },
   *   };
   * }
   * ```
   */
  async aiGetModels(): Promise<AiModelList> {
    return { models: [], defaultModel: "" };
  }
  async getActionTypes(): Promise<ActionTypeDef[]> {
    return [];
  }
  async executeAction(
    _actionType: string,
    _paramsJson: string
  ): Promise<ActionResult> {
    return { success: false, error: "Not implemented", result: "" };
  }
  async getTriggerTypes(): Promise<TriggerTypeDef[]> {
    return [];
  }
  async getUiContributions(): Promise<UiContribution[]> {
    return [];
  }
  /** Handle a call from this plugin's UI iframe (`CallFromUi`).
   *
   * Override this to implement UI→backend communication. `paramsJson` is the
   * raw JSON the iframe sent. Return either:
   *
   * - a `UiCallResult` (`{ resultJson, error }`) — used verbatim;
   * - a string — used as `resultJson` as-is;
   * - any other value — auto-serialized into `resultJson`;
   * - `null`/`undefined` — an empty success.
   *
   * A thrown error is reported in the response's `error` field. */
  async handleUiCall(method: string, _paramsJson: string): Promise<unknown> {
    return { error: `No UI call handler implemented (method: ${method})` };
  }
  /** Override for instance-aware calls. Default forwards to the existing handler. */
  async handleWidgetUiCall(method: string, paramsJson: string, _widget?: WidgetContext): Promise<unknown> {
    return this.handleUiCall(method, paramsJson);
  }
  async onConfigChanged(_config: Record<string, unknown>): Promise<void> {}
  /** Called when the daemon's UI language changes. Override to update locale. */
  async onLanguageChanged(_language: string): Promise<void> {}
  /** Called when active trigger types change. Override for custom logic. */
  async onActiveTriggers(_activeTypes: string[]): Promise<void> {}
  async onShutdown(): Promise<void> {}
  async healthCheck(): Promise<{ healthy: boolean; status: string }> {
    return { healthy: true, status: "ok" };
  }

  // ── Events ──

  /** Source id hint used by this plugin. Display-only now — daemon no longer filters. */
  sourceId(): string { return ""; }

  /** Daemon host event types to subscribe to. Chat events are NOT here —
   * override `onConversationEvent` instead (fed by the chat firehose). */
  subscribedEvents(): string[] { return []; }

  /** Raw event handler (fallback for untyped daemon events). */
  async onEvent(_eventType: string, _payload: Record<string, unknown>): Promise<void> {}

  /** Called for every chat event in every conversation — tool calls, text
   * deltas, user messages, errors. Only fires for plugins with the `client`
   * capability. `event` is a decoded `ConversationEventMsg`. */
  async onConversationEvent(_convId: string, _event: Record<string, unknown>): Promise<void> {}

  /**
   * The voice core changed state. **The first call is not a transition:** a
   * subscription opens with a snapshot — a `state_changed` whose `previous`
   * equals `current`, the state the core is in now — and again after every
   * reconnect, so compare the two before acting on a change. Needs
   * `state_changed` in {@link subscribedEvents}. From Astra 0.2.9; on 0.2.8 the
   * stream starts silent — wait for events.
   */
  async onStateChanged(_event: StateChangedEvent): Promise<void> {}

  async onCommandTriggered(_event: CommandTriggeredEvent): Promise<void> {}

  async onCommandCompleted(_event: CommandCompletedEvent): Promise<void> {}

  // ── Convenience methods ──

  /** Log an info message to the daemon. */
  async logInfo(msg: string): Promise<void> { if (this.host) await this.host.log("info", msg); }
  /** Log a warning message to the daemon. */
  async logWarn(msg: string): Promise<void> { if (this.host) await this.host.log("warn", msg); }
  /** Log an error message to the daemon. */
  async logError(msg: string): Promise<void> { if (this.host) await this.host.log("error", msg); }
  /**
   * Fire a trigger with an optional payload object (auto-serialized).
   * A plugin fires only its own triggers: a bare name means this plugin's `plugin__<id>__<name>`, and a built-in type (`text`, `hotkey`, `reminder`, `calendar_event`, `schedule`, `random_result`) or another plugin's `plugin__<other>__…` name is refused by the daemon.
   */
  async fireTrigger(triggerType: string, payload?: Record<string, unknown>): Promise<void> {
    if (this.host) await this.host.fireTrigger(triggerType, payload ? JSON.stringify(payload) : "{}");
  }
  /** Push an event to this plugin's UI contributions (the reverse of `handleUiCall`). */
  async pushToUi(event: string, payload?: Record<string, unknown>): Promise<void> {
    if (this.host) await this.host.pushToUi(event, payload ? JSON.stringify(payload) : "{}");
  }
  /** Publish a variable commands and other plugins can read. */
  async setVariable(name: string, value: string, scope: string = "session"): Promise<void> {
    if (this.host) await this.host.setVariable(name, value, scope);
  }

  // ── Internal ──

  private parseArgs(): { daemonAddr: string; pluginId: string; authToken: string } {
    const args = process.argv.slice(2);
    let daemonAddr = "";
    let pluginId = "";
    let authToken = "";
    for (const arg of args) {
      if (arg.startsWith("--daemon-addr=")) daemonAddr = arg.split("=", 2)[1];
      if (arg.startsWith("--plugin-id=")) pluginId = arg.split("=", 2)[1];
      if (arg.startsWith("--auth-token=")) authToken = arg.split("=", 2)[1];
    }
    if (!daemonAddr || !pluginId) {
      console.error("Usage: --daemon-addr=HOST:PORT --plugin-id=ID");
      this.exitProcess(1);
    }
    return { daemonAddr, pluginId, authToken };
  }

  /** Whether the subclass replaced one of `Plugin`'s own methods. */
  private overrides(name: keyof Plugin): boolean {
    return (this as any)[name] !== (Plugin.prototype as any)[name];
  }

  /** Whether `aiGetModels` names a model now — `false` when it fails. */
  private async listsModels(): Promise<boolean> {
    try {
      const { models } = await this.aiGetModels();
      return (models ?? []).length > 0;
    } catch (e) {
      console.warn(`aiGetModels failed while the plugin was starting; no model list: ${e}`);
      return false;
    }
  }

  /**
   * Whether this plugin draws native widgets: the daemon says its manifest
   * declares `native_widgets` (`ASTRA_PLUGIN_CAPABILITIES`, which the daemon
   * always sets), or — without a daemon, in a harness — it takes widget actions
   * or has published a set.
   */
  private drawsNativeWidgets(): boolean {
    const stated = process.env.ASTRA_PLUGIN_CAPABILITIES;
    if (stated !== undefined && stated.split(",").some((c) => c.trim() === "native_widgets")) {
      return true;
    }
    return this.overrides("nativeWidgetAction") || this.nativeWidgets.published;
  }

  private async discoverCapabilities(): Promise<string[]> {
    const caps: string[] = [];
    if ((await this.listTools()).length > 0) caps.push("tools");
    if ((await this.ttsListVoices()).length > 0) caps.push("tts");
    if ((await this.sttGetLanguages()).length > 0) caps.push("stt");
    // `aiComplete` decides this, not `aiGetModels` alone: the list is optional
    // and defaults to empty, so a provider that implemented the hook that
    // matters used to register without the capability that names it. The list
    // is asked for only when `aiComplete` did not decide — it may be fetched
    // from somewhere (`models: async (ctx) => …`) with a config that has not
    // arrived yet, and a list that fails must never stop the plugin starting.
    if (this.overrides("aiComplete") || (await this.listsModels())) caps.push("ai_provider");
    if (this.overrides("webSearch")) caps.push("web_search");
    if (this.overrides("imageGenerate")) caps.push("image_provider");
    if (this.overrides("musicControl")) caps.push("music_provider");
    if (this.drawsNativeWidgets()) caps.push("native_widgets");
    if ((await this.getActionTypes()).length > 0) caps.push("actions");
    if ((await this.getTriggerTypes()).length > 0) caps.push("triggers");
    if ((await this.getUiContributions()).length > 0) caps.push("ui_contributions");
    if (this.isClient()) caps.push("client");
    return caps;
  }

  /**
   * The complete `PluginCapabilityService` handler map — one entry per method
   * the proto declares, checked against the descriptor by `addServiceChecked`.
   *
   * Every entry dispatches to a real method on `Plugin`. An un-overridden hook
   * throws `HookUnimplemented`, which `wrapHandler` and `failStream` turn into
   * the transport's "no such hook" status — the daemon's `optional_hook` reads
   * that as absence rather than as a fault. That is the whole reason no entry
   * here is a hard-coded stub: "this plugin does not do TTS" and "this SDK
   * cannot do TTS" have to be distinguishable, and they are only distinguishable
   * if the second one has stopped being true.
   */
  private capabilityHandlers(): HandlerMap {
    return {
      ListTools: this.wrapHandler(this.handleListTools.bind(this)),
      CallTool: this.wrapHandler(this.handleCallTool.bind(this)),
      TtsSynthesize: this.wrapHandler(this.handleTtsSynthesize.bind(this)),
      TtsListVoices: this.wrapHandler(this.handleTtsListVoices.bind(this)),
      TtsGetConfigFields: this.wrapHandler(this.handleTtsGetConfigFields.bind(this)),
      SttGetLanguages: this.wrapHandler(this.handleSttGetLanguages.bind(this)),
      SttGetConfigFields: this.wrapHandler(this.handleSttGetConfigFields.bind(this)),
      AiGetModels: this.wrapHandler(this.handleAiGetModels.bind(this)),
      ExecuteAction: this.wrapHandler(this.handleExecuteAction.bind(this)),
      GetPluginActionTypes: this.wrapHandler(this.handleGetActionTypes.bind(this)),
      GetPluginTriggerTypes: this.wrapHandler(this.handleGetTriggerTypes.bind(this)),
      GetUiContributions: this.wrapHandler(this.handleGetUiContributions.bind(this)),
      CallFromUi: this.wrapHandler(this.handleCallFromUi.bind(this)),
      OnConfigChanged: this.wrapHandler(this.handleOnConfigChanged.bind(this)),
      OnActiveTriggers: this.wrapHandler(this.handleOnActiveTriggers.bind(this)),
      OnLanguageChanged: this.wrapHandler(this.handleOnLanguageChanged.bind(this)),
      Shutdown: this.wrapHandler(this.handleShutdown.bind(this)),
      HealthCheck: this.wrapHandler(this.handleHealthCheck.bind(this)),
      TtsActivate: this.wrapHandler(this.handleTtsActivate.bind(this)),
      SttLoad: this.wrapHandler(this.handleSttLoad.bind(this)),
      SttUnload: this.wrapHandler(this.handleSttUnload.bind(this)),
      SttGetLoadState: this.wrapHandler(this.handleSttGetLoadState.bind(this)),
      WebSearch: this.wrapHandler(this.handleWebSearch.bind(this)),
      ImageGenerate: this.wrapHandler(this.handleImageGenerate.bind(this)),
      ImageGetModels: this.wrapHandler(this.handleImageGetModels.bind(this)),
      MusicControl: this.wrapHandler(this.handleMusicControl.bind(this)),
      MusicGetQueue: this.wrapHandler(this.handleMusicGetQueue.bind(this)),
      MusicSearch: this.wrapHandler(this.handleMusicSearch.bind(this)),
      MusicPlay: this.wrapHandler(this.handleMusicPlay.bind(this)),
      NativeWidgetAction: this.wrapHandler(this.handleNativeWidgetAction.bind(this)),
      // Streaming RPCs.
      TtsSynthesizeStream: this.wrapStream(this.handleTtsSynthesizeStream.bind(this)),
      SttProcess: this.wrapStream(this.handleSttProcess.bind(this)),
      AiComplete: this.wrapStream(this.handleAiComplete.bind(this)),
      MusicSubscribe: this.wrapStream(this.handleMusicSubscribe.bind(this)),
      NativeWidgetSubscribe: this.wrapStream(this.handleNativeWidgetSubscribe.bind(this)),
    } as unknown as HandlerMap;
  }

  /**
   * Unary handler wrapper. Three outcomes, three different answers:
   *
   * - `HookUnimplemented` → `UNIMPLEMENTED`, i.e. "this hook is absent".
   * - a `PluginError` → its fixed transport status. These hooks have no in-band
   *   failure slot, which is the one place `grpcStatus()` is right.
   * - anything else → `INTERNAL`, the honest answer for an unclassified throw.
   */
  private wrapHandler(handler: (call: any) => Promise<any>) {
    return (call: any, callback: grpc.sendUnaryData<any>) => {
      // Every unary capability call enters the invocation store here, not on
      // the three arms the daemon stamps today. A rule naming specific arms
      // goes stale in silence: a fourth stamped call site would produce a lease
      // this SDK receives and drops, with nothing anywhere reporting it. A call
      // with no lease enters no store at all, so this costs one map lookup.
      // Two stores, entered together and read apart. The lease comes off the
      // metadata and the invocation out of the request body; a call may carry
      // either, both or neither, and neither may stand in for the other.
      withCause(causeFromCall(call), () =>
        withInvocation(invocationFromCall(call), () => handler(call)),
      )
        .then((result) => callback(null, result))
        .catch((err: unknown) => {
          if (err instanceof HookUnimplemented) {
            callback({ code: grpc.status.UNIMPLEMENTED, details: err.message });
            return;
          }
          callback(PluginError.from(err).toServiceError());
        });
    };
  }

  /**
   * The streaming counterpart of `wrapHandler`'s invocation store.
   *
   * The three streaming handlers are bound straight into the map because their
   * error path is `failStream`, not a callback — but they hand a context to
   * plugin code just as the unary ones do, so a trigger fired from inside one
   * must be attributed the same way.
   */
  private wrapStream(handler: (call: any) => unknown) {
    return (call: any) =>
      withCause(causeFromCall(call), () =>
        withInvocation(invocationFromCall(call), () => handler(call)),
      );
  }

  /** The same three outcomes, on a server-streaming call. */
  private failStream(call: any, err: unknown): void {
    if (err instanceof HookUnimplemented) {
      call.emit("error", { code: grpc.status.UNIMPLEMENTED, details: err.message });
      return;
    }
    call.emit("error", PluginError.from(err).toServiceError());
  }

  // ── gRPC handlers ──

  private async handleListTools(_call: any) {
    const tools = await this.listTools();
    return {
      tools: tools.map((t) => ({
        name: t.name,
        description: t.description,
        parametersJson: t.parametersJson,
        // Always present on the wire: `false` is what an absent flag means, and
        // a hand-written `listTools` that never heard of the field sends it too.
        wantsAttachments: t.wantsAttachments === true,
      })),
    };
  }

  private async handleCallTool(call: any) {
    const { toolName, argumentsJson } = call.request;
    // The pictures are a field in the BODY, like the invocation, and belong to
    // this one call: they enter their own store here, around the handler, and
    // `ctx.attachments` reads them back. An empty list enters too, so a call
    // nested inside another can never see the outer call's pictures.
    const attachments = attachmentsFromCall(call);
    // In-band, never a gRPC error: a failed tool call is data the AI loop has
    // to read. "You have no API key configured" is the model's cue to tell the
    // user what to do, and a transport error hides it from the model entirely.
    try {
      const result = await withAttachments(attachments, () => this.callTool(toolName, argumentsJson));
      return {
        success: result.success,
        result: result.result,
        error: result.error || "",
        errorDetail: result.errorDetail,
      };
    } catch (e: unknown) {
      return PluginError.from(e).toResponse();
    }
  }

  private async handleTtsSynthesize(call: any) {
    const { text, voiceId, speed, pitch } = call.request;
    const audio = await this.ttsSynthesize(text, voiceId, speed, pitch);
    return {
      audioData: audio.data,
      format: audio.format,
      sampleRate: audio.sampleRate,
      durationMs: audio.durationMs,
    };
  }

  private async handleTtsListVoices(_call: any) {
    const voices = await this.ttsListVoices();
    return {
      voices: voices.map((v) => ({
        id: v.id,
        name: v.name,
        language: v.language,
        gender: v.gender,
        previewUrl: v.previewUrl || "",
      })),
    };
  }

  private async handleSttGetLanguages(_call: any) {
    const languages = await this.sttGetLanguages();
    return { languages };
  }

  // `PluginConfigFieldsResponse.config_fields` is loaded with `keepCase: false`,
  // so the wire object's key is `configFields`. A `config_fields` key is silently
  // dropped by protobufjs and the daemon sees an empty field list.

  private async handleTtsGetConfigFields(_call: any) {
    return { configFields: await this.ttsConfigFields() };
  }

  private async handleSttGetConfigFields(_call: any) {
    return { configFields: await this.sttConfigFields() };
  }

  /** Bidi-streaming `SttProcess`. Streams live into `sttTranscribeStream` when
   *  the plugin has one; otherwise buffers the utterance for `sttTranscribe`. */
  private handleSttProcess(call: any): void {
    if (this.overrides("sttTranscribeStream")) {
      void this.sttProcessStreaming(call);
      return;
    }

    const chunks: Buffer[] = [];
    let sampleRate = 0;
    let options: SttOptions | undefined;
    let finished = false;
    const finish = async () => {
      if (finished) return;
      finished = true;
      try {
        const ev = await this.sttTranscribe(Buffer.concat(chunks), sampleRate, options);
        call.write(sttEventWire(ev));
        call.end();
      } catch (e: unknown) {
        this.failStream(call, e);
      }
    };
    call.on("data", (chunk: any) => {
      if (sampleRate === 0 && chunk.sampleRate) sampleRate = chunk.sampleRate;
      // Per-utterance decoding options ride on the first chunk only.
      if (!options && chunk.options) options = chunk.options as SttOptions;
      if (chunk.data && chunk.data.length) chunks.push(Buffer.from(chunk.data));
      if (chunk.isLast) void finish();
    });
    call.on("end", () => {
      void finish();
    });
  }

  /**
   * The streaming half: an async queue between the inbound gRPC stream and the
   * plugin's generator.
   *
   * Bounded at `limits.STT_AUDIO_CHANNEL_CAPACITY`, the same number the
   * daemon's half of the bridge uses — the smaller of two channels in series is
   * the real capacity, and a smaller SDK-side buffer is exactly how streaming
   * STT once lost everything past the first fraction of an utterance. Past the
   * bound the gRPC stream is paused, so the sender feels the back-pressure
   * rather than the audio being dropped.
   */
  private async sttProcessStreaming(call: any): Promise<void> {
    const queue: AudioChunk[] = [];
    let waiting: (() => void) | null = null;
    let ended = false;
    let paused = false;
    let options: SttOptions | undefined;
    let sawFirst = false;

    const wake = () => {
      const w = waiting;
      waiting = null;
      w?.();
    };

    call.on("data", (chunk: any) => {
      if (!sawFirst) {
        sawFirst = true;
        if (chunk.options) options = chunk.options as SttOptions;
      }
      queue.push({
        data: chunk.data && chunk.data.length ? Buffer.from(chunk.data) : Buffer.alloc(0),
        isLast: !!chunk.isLast,
        sampleRate: chunk.sampleRate || 0,
      });
      if (queue.length >= STT_AUDIO_CHANNEL_CAPACITY && !paused) {
        paused = true;
        call.pause();
      }
      wake();
    });
    call.on("end", () => {
      ended = true;
      wake();
    });
    call.on("error", () => {
      ended = true;
      wake();
    });

    const self = this;
    async function* audio(): AsyncGenerator<AudioChunk> {
      for (;;) {
        while (queue.length === 0 && !ended) {
          await new Promise<void>((resolve) => {
            waiting = resolve;
          });
        }
        if (queue.length === 0) return;
        const chunk = queue.shift()!;
        if (paused && queue.length < STT_AUDIO_CHANNEL_CAPACITY) {
          paused = false;
          call.resume();
        }
        yield chunk;
        if (chunk.isLast) return;
      }
    }

    try {
      for await (const ev of self.sttTranscribeStream(audio(), options)) {
        call.write(sttEventWire(ev));
      }
      call.end();
    } catch (e: unknown) {
      this.failStream(call, e);
    }
  }

  /** Server-streaming TTS. Unrouted daemon-side today; see the hook doc. */
  private async handleTtsSynthesizeStream(call: any): Promise<void> {
    const { text, voiceId, speed, pitch } = call.request;
    try {
      // Held one behind, so `isLast` lands on the real last chunk instead of on
      // an empty trailing one. The daemon's reader stops at `isLast`; an author
      // who already set it keeps it.
      let pending: AudioChunk | null = null;
      for await (const value of this.ttsSynthesizeStream(text, voiceId, speed, pitch)) {
        const chunk: AudioChunk = Buffer.isBuffer(value) ? { data: value } : value;
        if (pending) call.write(audioChunkWire(pending));
        pending = chunk;
      }
      if (pending) call.write(audioChunkWire({ ...pending, isLast: true }));
      call.end();
    } catch (e: unknown) {
      this.failStream(call, e);
    }
  }

  private async handleTtsActivate(call: any) {
    const { cek, voiceId } = call.request;
    await this.ttsActivate(Buffer.from(cek ?? []), voiceId ?? "");
    return {};
  }

  private async handleSttLoad(call: any) {
    await this.sttLoad(call.request.modelPath ?? "", !!call.request.useGpu);
    return {};
  }

  private async handleSttUnload(_call: any) {
    await this.sttUnload();
    return {};
  }

  private async handleSttGetLoadState(_call: any) {
    const status = await this.sttLoadState();
    return { state: status.state, detail: status.detail ?? "" };
  }

  /** Server-streaming `AiComplete`. */
  private async handleAiComplete(call: any): Promise<void> {
    const req = aiRequestFromWire(call.request);
    let last: AiChunk | null = null;
    try {
      for await (const value of this.aiComplete(req)) {
        const chunk: AiChunk = typeof value === "string" ? { text: value } : value;
        last = chunk;
        call.write(aiChunkWire(chunk));
      }
    } catch (e: unknown) {
      if (e instanceof HookUnimplemented) {
        this.failStream(call, e);
        return;
      }
      // `PluginAiStreamChunk` HAS an in-band error slot, so the failure travels
      // as data the daemon's bridge already reads rather than as a transport
      // fault that would look like the plugin dying. The `error` oneof arm and
      // the structured `errorDetail` beside it are both set: the oneof is what
      // tells a receiver the stream ended badly, and an old daemon reads only
      // that.
      const err = PluginError.from(e);
      call.write({ error: err.toErrorString(), errorDetail: err.toDetail() });
      call.end();
      return;
    }
    // Terminate the stream for the author: a completion that never says `done`
    // leaves the daemon's reader waiting on a stream that has already closed,
    // and forgetting it is the easiest mistake to make here.
    if (!last || (!last.done && !last.error)) call.write({ done: true });
    call.end();
  }

  /**
   * A refusal the plugin MEANT travels in the body (`errorCode`), so the daemon
   * can tell "my allowance is spent, use the fallback" from "this plugin is
   * broken". Only a throw becomes a status; an un-overridden hook answers
   * UNIMPLEMENTED, the protocol's word for absent.
   */
  private async handleWebSearch(call: any) {
    const req = webSearchRequestFromWire(call.request ?? {});
    const answer = await this.webSearch(req);
    return webSearchResponseToWire(answer, req.count);
  }

  /**
   * The shape of `handleWebSearch`: a refusal the plugin MEANT travels in the
   * body (`errorCode`), so the daemon can tell "my allowance is spent, try the
   * person's own provider" from "this plugin is broken". Only a throw becomes a
   * status; an un-overridden hook answers UNIMPLEMENTED.
   */
  private async handleImageGenerate(call: any) {
    const req = imageRequestFromWire(call.request ?? {});
    return imageResponseToWire(await this.imageGenerate(req));
  }

  /** Optional: an un-overridden hook answers UNIMPLEMENTED, the daemon's "no list". */
  private async handleImageGetModels(_call: any) {
    return imageModelListWire(await this.imageGetModels());
  }

  // A refusal the plugin MEANT (`MusicRefusal`) travels in the body; any other
  // throw becomes a status, and an un-overridden hook answers UNIMPLEMENTED.

  private async handleMusicSubscribe(call: any): Promise<void> {
    if (!this.overrides("musicControl")) {
      this.failStream(call, new HookUnimplemented("this plugin is not a music provider"));
      return;
    }
    const signal = { cancelled: false };
    call.on?.("cancelled", () => {
      signal.cancelled = true;
    });
    try {
      for await (const snapshot of this.music.stream(undefined, signal)) {
        if (signal.cancelled) break;
        call.write(snapshot);
      }
      call.end();
    } catch (e: unknown) {
      this.failStream(call, e);
    }
  }

  /**
   * A session key this plugin never reported is answered `not_found` before the
   * hook runs. The daemon only sends keys it read from a snapshot;
   * `astra-plugin test` sends one nobody reports, and a hook that ignores the
   * key must not like the author's real track for it.
   */
  private refuseUnreported(sessionKey: string): void {
    if (sessionKey && this.overrides("musicControl") && !this.music.knowsSession(sessionKey)) {
      throw new MusicRefusal("not_found", `this plugin reports no session '${sessionKey}'`);
    }
  }

  private async handleMusicControl(call: any) {
    try {
      const req = musicControlFromWire(call.request ?? {});
      this.refuseUnreported(req.sessionKey);
      await this.musicControl(req);
      return {};
    } catch (e: unknown) {
      const refused = musicRefusalWire(e);
      if (refused) return refused;
      throw e;
    }
  }

  private async handleMusicGetQueue(call: any) {
    const req = musicQueueFromWire(call.request ?? {});
    try {
      this.refuseUnreported(req.sessionKey);
      const answer = await this.musicGetQueue(req);
      const queue: MusicQueue = Array.isArray(answer) ? { items: answer, currentIndex: -1 } : answer;
      return {
        items: queue.items.slice(0, req.limit).map(musicItemWire),
        currentIndex: queue.currentIndex,
      };
    } catch (e: unknown) {
      const refused = musicRefusalWire(e);
      if (refused) return { ...refused, currentIndex: -1 };
      throw e;
    }
  }

  private async handleMusicSearch(call: any) {
    const req = musicSearchFromWire(call.request ?? {});
    try {
      const items = await this.musicSearch(req);
      return { items: (items ?? []).slice(0, req.limit).map(musicItemWire) };
    } catch (e: unknown) {
      const refused = musicRefusalWire(e);
      if (refused) return refused;
      throw e;
    }
  }

  private async handleMusicPlay(call: any) {
    try {
      const req = musicPlayFromWire(call.request ?? {});
      this.refuseUnreported(req.sessionKey);
      const answer = await this.musicPlay(req);
      const played: MusicPlayed =
        answer && "itemRef" in answer ? { item: answer as MusicItem } : (answer as MusicPlayed) ?? {};
      return {
        played: played.item ? musicItemWire(played.item) : null,
        sessionKey: played.sessionKey ?? "",
      };
    } catch (e: unknown) {
      const refused = musicRefusalWire(e);
      if (refused) return refused;
      throw e;
    }
  }

  /**
   * The WHOLE set now, then on every publish — no heartbeat: Astra keeps the
   * last set until the next. A plugin that draws no widgets answers
   * UNIMPLEMENTED.
   */
  private async handleNativeWidgetSubscribe(call: any): Promise<void> {
    if (!this.drawsNativeWidgets()) {
      this.failStream(call, new HookUnimplemented("this plugin draws no native widgets"));
      return;
    }
    const abort = new AbortController();
    call.on?.("cancelled", () => abort.abort());
    try {
      for await (const set of this.nativeWidgets.stream(abort.signal)) {
        call.write(set);
      }
      call.end();
    } catch (e: unknown) {
      this.failStream(call, e);
    }
  }

  private async handleNativeWidgetAction(call: any) {
    await this.nativeWidgetAction(widgetActionFromWire(call.request ?? {}));
    return {};
  }

  private async handleAiGetModels(_call: any) {
    return aiModelListWire(await this.aiGetModels());
  }

  private async handleExecuteAction(call: any) {
    const { actionType, paramsJson } = call.request;
    try {
      const result = await this.executeAction(actionType, paramsJson);
      return {
        success: result.success,
        result: result.result,
        error: result.error || "",
        errorDetail: result.errorDetail,
      };
    } catch (e: unknown) {
      return PluginError.from(e).toResponse();
    }
  }

  private async handleGetActionTypes(_call: any) {
    const types = await this.getActionTypes();
    return { types };
  }

  private async handleGetTriggerTypes(_call: any) {
    const types = await this.getTriggerTypes();
    return { types };
  }

  private async handleGetUiContributions(_call: any) {
    const contributions = await this.getUiContributions();
    return { contributions: contributions.map(c => ({
      id: c.id || "",
      slot: c.slot || "",
      cssTarget: c.cssTarget || "",
      position: c.position || "",
      url: c.url || "",
      label: c.label || "",
      iconSvg: c.iconSvg || "",
      width: c.width || 0,
      height: c.height || 0,
      transparent: c.transparent || false,
      pointerEvents: c.pointerEvents !== false,
      zIndex: c.zIndex || 0,
      props: c.props || {},
      desktopWidget: c.desktopWidget,
    })) };
  }

  private async handleCallFromUi(call: any) {
    const method: string = call.request.method ?? "";
    const paramsJson: string = call.request.paramsJson ?? "";

    let result: unknown;
    try {
      result = await this.handleWidgetUiCall(method, paramsJson, call.request.widgetContext ?? undefined);
    } catch (e: unknown) {
      // The daemon relays `errorDetail` on to the panel as
      // `CallPluginFromUiResponse.error_detail`, so a plugin's own UI can render
      // the same config-field link a tool failure would.
      const err = PluginError.from(e);
      return { resultJson: "", error: err.toErrorString(), errorDetail: err.toDetail() };
    }

    if (result === null || result === undefined) return { resultJson: "", error: "" };
    if (typeof result === "string") return { resultJson: result, error: "" };
    if (typeof result === "object" && ("resultJson" in result || "error" in result)) {
      const r = result as UiCallResult;
      return { resultJson: r.resultJson ?? "", error: r.error ?? "", errorDetail: r.errorDetail };
    }
    try {
      return { resultJson: JSON.stringify(result), error: "" };
    } catch (e: any) {
      return {
        resultJson: "",
        error: `handleUiCall returned a non-serializable result: ${e.message}`,
      };
    }
  }

  private async handleOnConfigChanged(call: any) {
    const configJson = call.request.configJson;
    try {
      this.config = JSON.parse(configJson);
    } catch {
      this.config = {};
    }
    await this.onConfigChanged(this.config);
    return {};
  }

  private async handleOnActiveTriggers(call: any) {
    const types: string[] = call.request.triggerTypes || [];
    this.activeTriggers = new Set(types);
    await this.onActiveTriggers(types);
    return {};
  }

  private async handleOnLanguageChanged(call: any) {
    const language: string = call.request.language || "en";
    this.language = language;
    await this.onLanguageChanged(language);
    return {};
  }

  private async handleShutdown(_call: any) {
    await this.onShutdown();
    const timer = setTimeout(() => this.exitProcess(0), 100);
    if (typeof timer.unref === "function") timer.unref();
    return {};
  }

  private async handleHealthCheck(_call: any) {
    const { healthy, status } = await this.healthCheck();
    return { healthy, status };
  }

  /** Attach to the chat firehose — runs for the lifetime of the plugin
   *  process, auto-reconnecting on error. Events for every conversation are
   *  dispatched to `onConversationEvent`. */
  private startChatFirehose(): void {
    const connect = () => {
      if (!this.daemon || this.stopped) return;
      const stream = this.daemon.subscribeChatEvents({});
      console.log("Chat firehose active");
      stream.on("data", async (fe: any) => {
        try {
          if (fe?.event) {
            await this.onConversationEvent(fe.conversationId, fe.event);
          }
        } catch (e) {
          console.warn(`onConversationEvent handler threw: ${e}`);
        }
      });
      stream.on("error", (err: Error & { code?: grpc.status }) => {
        if (this.stopped) return;
        // A PERMISSION_DENIED here is not a hiccup. The daemon registers every
        // plugin as `ClientType::PluginClient` and its auth interceptor refuses
        // that identity on any gRPC path outside `/astra.PluginHostService/`
        // (SECURITY(auth S3-2), held in place by a consistency canary). Nothing
        // about that changes while the process runs, so this used to reconnect
        // every two seconds for the life of the plugin — the same line, for
        // ever, in the log pane a user opens to find out what is wrong. Say it
        // once, name the path that does work, and stop. UNIMPLEMENTED is folded
        // in for the same reason: a daemon that does not serve the rpc will not
        // start serving it in two seconds.
        if (
          err.code === grpc.status.PERMISSION_DENIED ||
          err.code === grpc.status.UNIMPLEMENTED
        ) {
          console.warn(
            `This daemon gives plugins no client session, so \`this.daemon\` is ` +
              `refused and \`onConversationEvent\` will never fire: ${err.message}. ` +
              `That is this daemon's answer to every plugin rather than a fault in ` +
              `this one, and it does not change while the daemon runs — so the chat ` +
              `firehose is NOT being retried. \`HostClient.sendChatMessage\` ` +
              `(permission \`send_chat_message\`) is the working way into a conversation.`
          );
          return;
        }
        console.warn(`Chat firehose error: ${err.message}, reconnecting...`);
        this.reconnect(connect);
      });
      stream.on("end", () => {
        if (this.stopped) return;
        console.log("Chat firehose ended, reconnecting...");
        this.reconnect(connect);
      });
    };
    connect();
  }

  /**
   * Reconnect in two seconds, unless `stopServing` has run.
   *
   * `unref`'d: a pending reconnect must not be the reason a process that has
   * finished its work stays alive — which is precisely what kept the level-2
   * harness's test runner from ever exiting.
   */
  private reconnect(connect: () => void): void {
    if (this.stopped) return;
    const timer = setTimeout(() => {
      if (!this.stopped) connect();
    }, 2000);
    if (typeof timer.unref === "function") timer.unref();
  }

  private startEventLoop(eventTypes: string[], excludeSourceId: string): void {
    const connect = () => {
      const stream = this.host!.subscribeEvents(eventTypes, excludeSourceId);
      console.log("Event subscription active");
      stream.on("data", async (event: any) => {
        let payload: Record<string, unknown> = {};
        try {
          payload = event.payloadJson ? JSON.parse(event.payloadJson) : {};
        } catch { /* ignore parse errors */ }
        await this.dispatchEvent(event.eventType, payload);
      });
      stream.on("error", (err: Error) => {
        if (this.stopped) return;
        console.warn(`Event stream error: ${err.message}, reconnecting...`);
        this.reconnect(connect);
      });
      stream.on("end", () => {
        if (this.stopped) return;
        console.log("Event subscription ended, reconnecting...");
        this.reconnect(connect);
      });
    };
    connect();
  }

  /**
   * Decode one daemon event and hand it to the typed hook, then to `onEvent`.
   *
   * The payload keys are the daemon's, and the daemon's are **snake_case**:
   * `AstraEvent` is `#[serde(tag = "type", rename_all = "snake_case")]`, and
   * `rename_all` on an enum renames its *variants*, not their fields. The two
   * `command_*` events are narrowed key by key by the daemon's
   * `plugins::event_view::for_plugin`, so the wire carries
   * `{"type":"command_triggered","command_id":…,"command_name":…,
   * "trigger_type":…,"run_id":…,"fired_by":…}`. This used to `as`-cast the
   * payload to a camelCase shape, which the compiler happily agreed was
   * `string` and which was `undefined` on every event forever.
   *
   * `@internal`, and not `private`, so the test harness delivers events through
   * this function instead of past it. A harness with its own dispatch would be
   * testing itself.
   */
  async dispatchEvent(eventType: string, payload: Record<string, unknown>): Promise<void> {
    const str = (key: string): string => {
      const value = payload[key];
      return typeof value === "string" ? value : "";
    };
    switch (eventType) {
      case "state_changed":
        await this.onStateChanged({ previous: str("previous"), current: str("current") });
        break;
      case "command_triggered":
        await this.onCommandTriggered({
          commandId: str("command_id"),
          commandName: str("command_name"),
          triggerType: str("trigger_type"),
          runId: str("run_id"),
          // `null` and not `""`: the daemon sends JSON null to every reader but
          // the one whose own fire started this command, and "no plugin" has to
          // be distinguishable from a plugin whose id is somehow empty.
          firedBy: typeof payload.fired_by === "string" ? payload.fired_by : null,
        });
        break;
      case "command_completed":
        await this.onCommandCompleted({
          commandId: str("command_id"),
          commandName: str("command_name"),
          success: payload.success === true,
        });
        break;
    }
    await this.onEvent(eventType, payload);
  }
}
