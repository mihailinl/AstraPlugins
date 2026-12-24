// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

import type { PluginErrorDetail } from "./errors.js";

/** A tool definition exposed to the AI. */
export interface ToolDef {
  name: string;
  description: string;
  parametersJson: string;
  /**
   * This tool wants the pictures the person attached to the message a call
   * answers; they arrive on `ctx.attachments` (or `currentAttachments()`).
   * Absent = `false`. Honoured only for a plugin granted the
   * `receive_attachments` permission, and only by an Astra built with the
   * `plugin-provider-slots` build feature (in no release yet); ignored
   * otherwise.
   */
  wantsAttachments?: boolean;
}

/** Result of a tool call. */
export interface ToolResult {
  success: boolean;
  result: string;
  error?: string;
  /**
   * The structured half of a failure (§5.2). Set it by throwing a
   * `PluginError` — the SDK fills this in and the matching `error` string
   * together, so the two cannot disagree. Returning `{ success: false, error }`
   * still works and leaves this unset: the SDK will not invent a code it was
   * not given, because the daemon acts on codes and a wrong one is worse than
   * none.
   */
  errorDetail?: PluginErrorDetail;
}

/** A TTS voice provided by the plugin. */
export interface VoiceInfo {
  id: string;
  name: string;
  language: string;
  gender: string;
  previewUrl?: string;
}

/** Synthesized audio data. */
export interface AudioData {
  data: Buffer;
  format: string;
  sampleRate: number;
  durationMs: number;
}

/** A speech-recognition result returned by `sttTranscribe`. */
export interface SttEvent {
  text: string;
  /** `true` for a complete transcription, `false` for an interim result. */
  isFinal?: boolean;
  /** Recognition confidence in 0.0..=1.0. */
  confidence?: number;
  /** Detected language code (e.g. "en"), or empty if unknown. */
  language?: string;
}

/**
 * What an AI-provider plugin says about driving one of its models
 * (`PluginAiModelHints`), on one model (`AiModelInfo.hints`) or for the whole
 * provider (`AiModelList.providerHints`).
 *
 * A hint changes only a turn Astra runs on that model, never the person's
 * settings, and only in a daemon built with the `plugin-provider-slots`
 * feature; any other daemon drives the model like every other one.
 */
export interface AiModelHints {
  /**
   * How the turn's tools reach this model. `""` (or absent) = Astra decides, as
   * for any model. `"all"` = this model does better with every tool in the
   * request than with discovering them through Tool Search: Astra then sends
   * every tool directly whenever they fit a larger budget (a quarter of the
   * window, at most 32k tokens). Never in the Max mode.
   */
  toolLoading?: "" | "all";
  /**
   * This model reads images: only then do the conversation's pictures reach it,
   * on `AiMessage.images`. A request can then carry up to 20 MiB of pictures;
   * this SDK's capability server receives messages up to
   * `limits.PLUGIN_MAX_MESSAGE_BYTES` (64 MiB).
   */
  acceptsImages?: boolean;
  /** The model's context window in tokens; 0 or absent = unknown. */
  contextWindow?: number;
  /**
   * The most this model can generate in one reply, in tokens; 0 or absent =
   * unknown. Astra never asks for more: `AiCompleteRequest.maxTokens` is lowered
   * to it. It is not sent as the default limit — a request asking for the
   * model's whole output on top of a long prompt can overflow the context
   * window, which an OpenAI-style API refuses.
   */
  maxOutputTokens?: number;
  /**
   * The reasoning levels this model accepts, in the words
   * `AiCompleteRequest.reasoningEffort` carries: `"off"`, `"low"`, `"medium"`,
   * `"high"`, `"max"`. They are the levels the person can pick for this model
   * and the ones a request is clamped to; a model that cannot reason at all
   * lists just `"off"`. Absent or empty = not stated: Astra decides from the
   * model's name, as for any model. Sent as written; a word Astra does not know
   * is ignored there, and `astra-plugin test` fails on it.
   */
  reasoningEfforts?: AiReasoningEffort[];
}

/**
 * A reasoning level a model can declare in `AiModelHints.reasoningEfforts`,
 * lowest first. The spellings providers use map onto these: OpenAI's `"none"`
 * is `"off"`, `"minimal"` is `"low"` and `"xhigh"` is `"max"`.
 */
export type AiReasoningEffort = "off" | "low" | "medium" | "high" | "max";

/** One model an AI-provider plugin offers in Astra's model picker. */
export interface AiModelInfo {
  id: string;
  name: string;
  /** How this model wants to be driven. Absent = the provider's (`providerHints`). */
  hints?: AiModelHints;
}

/**
 * What `aiGetModels` answers: the models Astra's picker offers. The model the
 * person picks arrives on `AiCompleteRequest.model`; an empty `model` there
 * means `defaultModel`.
 */
export interface AiModelList {
  models: AiModelInfo[];
  /** The model used when the person picked none. `""` or absent = the first in `models`. */
  defaultModel?: string;
  /**
   * How every model wants to be driven, for a model that carries no `hints` of
   * its own — whole: a model's own `hints` replace these, nothing is merged.
   * `toolLoading` and `acceptsImages` also apply to a model id the person typed;
   * `contextWindow` does not.
   */
  providerHints?: AiModelHints;
}

/** Result of executing an action. */
export interface ActionResult {
  success: boolean;
  result: string;
  error?: string;
  /** Structured failure detail (§5.2); see `ToolResult.errorDetail`. */
  errorDetail?: PluginErrorDetail;
}

/** Field definition for action/trigger config. */
export interface FieldDef {
  id: string;
  label: string;
  fieldType: string;
  placeholder?: string;
  defaultValue?: string;
  min?: number;
  max?: number;
  step?: number;
  /** Whether `min` is meaningful. proto3 cannot tell an unset `double` from 0,
   * so the daemon reads these flags, not the values. `Field.number` sets them. */
  hasMin?: boolean;
  hasMax?: boolean;
  hasStep?: boolean;
  options?: { value: string; label: string }[];
  conditions?: { fieldId: string; operator: string; value: string }[];
  description?: string;
  group?: string;
  groupLabel?: string;
  /** A tuning knob: Astra's Voice page folds a provider field marked so behind
   * its "Advanced settings" disclosure. Never mark one the provider needs to work. */
  advanced?: boolean;
}

/** Action type definition. */
export interface ActionTypeDef {
  type: string;
  label: string;
  iconSvg?: string;
  fields: FieldDef[];
  aiAvailable?: boolean;
  aiDescription?: string;
  aiPrimaryField?: string;
}

/** Trigger type definition. */
export interface TriggerTypeDef {
  type: string;
  label: string;
  iconSvg?: string;
  fields: FieldDef[];
}

/** Desktop grid geometry is in cells; readable dimensions are pixels. */
export interface WidgetFormat {
  id: string; label: string; url: string; previewUrl?: string;
  appearance?: "card" | "icon" | "bubble";
  defaultW: number; defaultH: number; minW: number; minH: number;
  maxW?: number; maxH?: number; fixedSize?: boolean;
  minPixelWidth?: number; minPixelHeight?: number;
}
export interface WidgetSurface {
  id: string; label?: string; url: string; kind: "popover" | "modal";
  width?: number; height?: number; minWidth?: number; minHeight?: number;
  maxWidth?: number; maxHeight?: number;
}
export interface DesktopWidget {
  repeatable?: boolean; formats: WidgetFormat[]; surfaces?: WidgetSurface[];
  configFields?: FieldDef[]; settingsSurface?: string;
}
/** Context attached automatically to backend calls; configJson is instance configuration. */
export interface WidgetContext {
  widgetId: string; instanceId: string; formatId: string; viewId: string;
  preview: boolean; active: boolean; width: number; height: number; configJson: string;
}

/** UI contribution definition — targets a named slot or CSS selector. */
export interface UiContribution {
  id: string;
  slot?: string;
  cssTarget?: string;
  position?: string;
  url: string;
  label?: string;
  iconSvg?: string;
  width?: number;
  height?: number;
  transparent?: boolean;
  pointerEvents?: boolean;
  zIndex?: number;
  props?: Record<string, string>;
  desktopWidget?: DesktopWidget;
}

/** @deprecated Use UiContribution instead */
export type UiPanel = UiContribution;

/** Explicit answer to a `CallFromUi` request — mirrors `PluginUiCallResponse`. */
export interface UiCallResult {
  /** JSON handed back to the iframe. */
  resultJson?: string;
  /** Non-empty means the call failed. */
  error?: string;
  /**
   * Structured failure detail (§5.2). The daemon relays it to the panel as
   * `CallPluginFromUiResponse.error_detail`, so a plugin's own UI can render
   * the same config-field link a tool failure would.
   */
  errorDetail?: PluginErrorDetail;
}

// ── §5.4 hook payloads ───────────────────────────────────────────────────────

/**
 * One slice of PCM, in either direction.
 *
 * `sampleRate` is read on the first chunk of a stream only — the protocol says
 * so, and repeating it costs nothing but says nothing either.
 */
export interface AudioChunk {
  data: Buffer;
  /** The SDK sets this on the last chunk it sends for you. */
  isLast?: boolean;
  sampleRate?: number;
  /** STT request stream, first chunk only. Never set on the TTS side. */
  options?: SttOptions;
}

/**
 * Per-utterance decoding options, carried on the first chunk of `SttProcess`.
 * A recognizer ignores what it has no notion of; nothing here is required.
 */
export interface SttOptions {
  /** BCP-47-ish code, or "" for auto-detect. */
  language?: string;
  /** Decoding bias — wake-word spellings, names the user says a lot. */
  initialPrompt?: string;
}

/**
 * Mirrors `SttLoadStateResponse.State`.
 *
 * `NOT_NEEDED` is what the daemon assumes when the hook is absent, so a plugin
 * that answers it says the same thing as one that does not implement the hook.
 */
export type SttLoadState = "NOT_NEEDED" | "UNLOADED" | "LOADING" | "READY" | "FAILED";

/** What `sttLoadState` answers. `detail` explains a `FAILED`. */
export interface SttLoadStatus {
  state: SttLoadState;
  detail?: string;
}

/** What `sttLoad` is told: a daemon-resolved model path and the GPU toggle. */
export interface SttLoadRequest {
  /** Absolute path the daemon resolved, or "" for the provider's default. */
  modelPath: string;
  /** False on the daemon's degraded retry after a GPU load failed. */
  useGpu: boolean;
}

/** One tool call the model asked for, or that a provider is reporting. */
export interface AiToolCall {
  id: string;
  name: string;
  argumentsJson: string;
}

/** One picture on an `AiMessage`: its bytes as they are, never re-encoded. */
export interface AiImage {
  /** `"image/png"`, `"image/jpeg"`, `"image/webp"` or `"image/gif"`. */
  mimeType: string;
  data: Buffer;
  /** The name it was attached under, or `""`. */
  filename: string;
}

/** One conversation turn handed to a provider. */
export interface AiMessage {
  role: string; // "user" | "assistant" | "system" | "tool"
  content: string;
  toolCallId?: string;
  toolCalls?: AiToolCall[];
  /**
   * The pictures on this message — what the person attached, or what a tool
   * showed the model. Sent only to a model whose hints say `acceptsImages`
   * (by a daemon built with `plugin-provider-slots`); empty for any other.
   */
  images?: AiImage[];
}

/** Everything the daemon knows about one completion. */
export interface AiCompleteRequest {
  messages: AiMessage[];
  tools: ToolDef[];
  systemPrompt: string;
  temperature: number;
  /**
   * The most the reply may generate: the person's own limit when they set one,
   * else 4096 — or `0` for a plugin whose `aiMaxTokensZeroIsDefault()` answers
   * `true` (`ai.maxTokensZeroIsDefault` in `plugin({...})`). A number is never
   * above the model's `AiModelHints.maxOutputTokens`. **`0` means "use your
   * provider's default limit": leave the field out of the upstream request,
   * never send `0`** (an OpenAI-style API answers `max_tokens: 0` with a 400;
   * Anthropic's needs a positive number, so send the model's own maximum
   * there). An Astra that predates the opt-in sends 4096.
   */
  maxTokens: number;
  /** The model the person picked from `aiGetModels`' list (or typed); `""` = your `defaultModel`. */
  model: string;
  /**
   * `"" | "auto" | "off" | "low" | "medium" | "high" | "max"`.
   *
   * A string, not an enum, and the proto says why: an unrecognised enum value
   * arrives silently zeroed, making "this plugin is old" indistinguishable from
   * "the user chose auto". `""` means the daemon did not say, and that is not
   * the same as `"auto"`.
   */
  reasoningEffort: string;
  /**
   * Whether the user wants the reasoning shown. When false, do not spend tokens
   * producing `thinking` chunks nobody will read.
   */
  showReasoning: boolean;
}

/**
 * One piece of a streamed completion — exactly one kind per chunk.
 *
 * The wire field is a `oneof`, so a chunk that sets two things is a chunk the
 * daemon reads one of. The SDK resolves that with a fixed precedence (error,
 * tool call, thinking, done, text) rather than leaving it to chance.
 */
export interface AiChunk {
  /** A text delta. Yielding a bare `string` means this. */
  text?: string;
  /** A reasoning delta. Only worth producing when `showReasoning`. */
  thinking?: string;
  toolCall?: AiToolCall;
  /** The stream is over. The SDK appends one when your generator returns. */
  done?: boolean;
  /** The completion failed. Prefer throwing a `PluginError`. */
  error?: string;
}

/**
 * Colours, wallpaper and shader a plugin contributes to the active Astra theme.
 *
 * Gated on the `set_theme_contribution` permission, which Phase 4 classes
 * high-risk: this is a plugin repainting the user's whole application, so the
 * daemon refuses it below Tier 1 no matter what the manifest asks for.
 */
export interface ThemeContribution {
  themeName: string;
  themeDescription?: string;
  /** CSS custom properties, e.g. `{ "--accent": "#7c5cff" }`. */
  cssVariables?: Record<string, string>;
  /** Path relative to the plugin's `ui/` directory. */
  wallpaperPath?: string;
  wallpaperMode?: string; // "cover" | "contain" | "tile"
  wallpaperOpacity?: number;
  /** GLSL replacing the built-in Threads effect. */
  fragmentShader?: string;
  effectConfigJson?: string;
}

// ── web search ───────────────────────────────────────────────────────────────

/**
 * How recent a search's results must be. `""` is no restriction. A value the
 * SDK does not know (a newer daemon's sixth) arrives as `""`, so a provider
 * answers too broadly rather than not at all.
 */
export type WebSearchFreshness = "" | "day" | "week" | "month" | "year";

/**
 * One web search, as the daemon asks a `web_search` provider for it.
 *
 * The daemon has already validated the query and normalised the region, so a
 * provider maps these fields onto its own API and nothing more. Empty strings
 * mean "not asked for".
 */
export interface WebSearchRequest {
  /** What the model searched for. */
  query: string;
  /** How many hits to return, 1..=`WebSearch.MAX_COUNT`. Fewer is fine; the SDK cuts a longer answer. */
  count: number;
  freshness: WebSearchFreshness;
  /** ISO 3166-1 alpha-2, upper case (`"DE"`), or `""`. */
  country: string;
  /** ISO 639-1, lower case (`"de"`), or `""`. */
  language: string;
}

/** One search result. */
export interface WebSearchHit {
  title: string;
  /** `http` or `https` only — the daemon drops a hit with any other scheme. */
  url: string;
  /** Plain text. The daemon strips markup anyway, but text reads better. */
  snippet?: string;
  /** `YYYY-MM-DD` when the source dates the page. */
  published?: string;
}

/**
 * Why a provider did not search. Each code changes what the daemon does next:
 * `quota` falls back to the next provider in the user's chain, `rate_limited`
 * may carry `retryAfterSecs`, `auth` is a refused key, `not_configured` a
 * missing one, `unavailable` anything else.
 */
export type WebSearchErrorCode =
  | "quota"
  | "rate_limited"
  | "auth"
  | "not_configured"
  | "unavailable";

/**
 * A provider's answer: hits, or the refusal it means. A refusal is an ANSWER,
 * not a throw — throwing tells the daemon this plugin is broken. Build one
 * with `WebSearch.hits(...)` / `WebSearch.refuse(...)`, or return a bare
 * `WebSearchHit[]`.
 */
export interface WebSearchResponse {
  hits?: WebSearchHit[];
  /** Absent when the search ran (even with no hits). */
  errorCode?: WebSearchErrorCode;
  /** Short and in English: the model reads it. */
  errorMessage?: string;
  /** With `rate_limited`: seconds to wait, 0 when unknown. */
  retryAfterSecs?: number;
}

const WEB_SEARCH_ERROR_CODES: readonly WebSearchErrorCode[] = [
  "quota",
  "rate_limited",
  "auth",
  "not_configured",
  "unavailable",
];

/** Builders for a `web_search` provider's answer. */
export const WebSearch = {
  /** The most hits the daemon ever asks for. */
  MAX_COUNT: 10,
  /** Every refusal code the daemon reads. */
  ERROR_CODES: WEB_SEARCH_ERROR_CODES,
  /** The search ran. An empty list is a search with no results. */
  hits: (hits: WebSearchHit[]): WebSearchResponse => ({ hits }),
  /**
   * The search did not run, for `code`'s reason. `code` is checked here, so a
   * typo fails in the plugin's own test rather than reaching the daemon as an
   * unknown code it reads as `unavailable`.
   */
  refuse: (
    code: WebSearchErrorCode,
    message: string,
    retryAfterSecs = 0
  ): WebSearchResponse => {
    if (!WEB_SEARCH_ERROR_CODES.includes(code)) {
      throw new TypeError(
        `"${code}" is not a web search error code; use one of ${WEB_SEARCH_ERROR_CODES.join(", ")}`
      );
    }
    return { errorCode: code, errorMessage: message, retryAfterSecs: Math.max(0, retryAfterSecs) };
  },
};

// ── image provider ───────────────────────────────────────────────────────────

/**
 * One picture to draw, as the daemon asks an `image_provider` for it. The
 * daemon asks for ONE picture per call; a person who asked for four costs four
 * calls.
 */
export interface ImageRequest {
  /** What to draw, as the model wrote it. */
  prompt: string;
  /**
   * One of `ImageGeneration.ASPECT_RATIOS` (`"16:9"`), or `""` for the model's
   * own default. Passed on as the daemon sent it: map it onto your API, and
   * draw at your default when you cannot.
   */
  aspectRatio: string;
  /** The model the person chose — an id from `imageGetModels`, or typed — and `""` for your default. */
  model: string;
  /**
   * The pictures the person attached to edit or draw from (`generate_image`'s
   * `edit`), bytes as they are. Sent only for a model your `imageGetModels`
   * list marks `acceptsInputImages`; empty for any other, so a provider that
   * lists no models never receives one.
   */
  inputImages: AiImage[];
}

/**
 * Why a provider did not draw. Each code changes what the daemon does next:
 * `refused` (the prompt itself was declined) ends the call; `quota`,
 * `rate_limited` (may carry `retryAfterSecs`), `not_configured` and
 * `unavailable` let the daemon try the person's own image provider.
 */
export type ImageErrorCode =
  | "quota"
  | "rate_limited"
  | "not_configured"
  | "unavailable"
  | "refused";

/**
 * A provider's answer: the picture, or the refusal it means. A refusal is an
 * ANSWER, not a throw — throwing tells the daemon this plugin is broken. Build
 * one with `ImageGeneration.drawn(...)` / `ImageGeneration.refuse(...)`, or
 * return the picture's bytes.
 */
export interface ImageResponse {
  /**
   * PNG, JPEG or WEBP bytes. The daemon checks them by their own signature, so
   * anything else is refused however it is labelled. Absent on a refusal.
   */
  data?: Buffer | Uint8Array;
  /** `"image/png"`, `"image/jpeg"` or `"image/webp"`. Read from the bytes when absent; informational. */
  mimeType?: string;
  /** Any text the model wrote beside the picture. */
  caption?: string;
  /** Absent when a picture was drawn. */
  errorCode?: ImageErrorCode;
  /** Short and in English: the model reads it. */
  errorMessage?: string;
  /** With `rate_limited`: seconds to wait, 0 when unknown. */
  retryAfterSecs?: number;
}

/** One image model an `image_provider` plugin offers in Astra's picker. */
export interface ImageModelInfo {
  id: string;
  name: string;
  /** The model takes pictures to edit or draw from: only then does the daemon send `inputImages`. */
  acceptsInputImages?: boolean;
}

/**
 * What `imageGetModels` answers: the image models Astra's picker offers. The
 * model the person picks arrives on `ImageRequest.model`; an empty `model`
 * there means `defaultModel`.
 */
export interface ImageModelList {
  models: ImageModelInfo[];
  /** The model used when the person picked none. `""` or absent = the first in `models`. */
  defaultModel?: string;
}

const IMAGE_ERROR_CODES: readonly ImageErrorCode[] = [
  "quota",
  "rate_limited",
  "not_configured",
  "unavailable",
  "refused",
];

const IMAGE_ASPECT_RATIOS: readonly string[] = ["1:1", "16:9", "9:16", "4:3", "3:4"];

/**
 * A picture's type, read from its own first bytes: `"image/png"`,
 * `"image/jpeg"` or `"image/webp"` — the three the daemon accepts — else `""`.
 */
function imageMimeTypeOf(data: Uint8Array): string {
  const starts = (bytes: number[]) => bytes.every((b, i) => data[i] === b);
  if (starts([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) return "image/png";
  if (starts([0xff, 0xd8, 0xff])) return "image/jpeg";
  const ascii = (from: number, to: number) => Buffer.from(data.subarray(from, to)).toString("latin1");
  if (data.length >= 12 && ascii(0, 4) === "RIFF" && ascii(8, 12) === "WEBP") return "image/webp";
  return "";
}

/** Builders for an `image_provider`'s answer. */
export const ImageGeneration = {
  /** Every aspect ratio the daemon sends today. `""` is the model's own default. */
  ASPECT_RATIOS: IMAGE_ASPECT_RATIOS,
  /** Every refusal code the daemon reads. */
  ERROR_CODES: IMAGE_ERROR_CODES,
  /** A picture's type, read from its bytes; `""` when it is none of PNG, JPEG, WEBP. */
  mimeTypeOf: imageMimeTypeOf,
  /** The picture was drawn. `mimeType` is read from the bytes when not given. */
  drawn: (
    data: Buffer | Uint8Array,
    opts: { mimeType?: string; caption?: string } = {}
  ): ImageResponse => ({
    data,
    mimeType: opts.mimeType || imageMimeTypeOf(data),
    caption: opts.caption ?? "",
  }),
  /**
   * No picture, for `code`'s reason. `code` is checked here, so a typo fails in
   * the plugin's own test rather than reaching the daemon as an unknown code it
   * reads as `unavailable`.
   */
  refuse: (code: ImageErrorCode, message: string, retryAfterSecs = 0): ImageResponse => {
    if (!IMAGE_ERROR_CODES.includes(code)) {
      throw new TypeError(
        `"${code}" is not an image error code; use one of ${IMAGE_ERROR_CODES.join(", ")}`
      );
    }
    return { errorCode: code, errorMessage: message, retryAfterSecs: Math.max(0, retryAfterSecs) };
  },
};

/** One chunk of the assistant's reply to `host.sendChatMessage`. */
export interface ChatChunk {
  /** A text delta, when this chunk carries one. */
  text?: string;
  /** True on the terminating chunk. */
  done?: boolean;
  /** Non-empty when the turn failed. */
  error?: string;
  messageId?: string;
  /** Structured failure detail (§5.2), set alongside `error`. */
  errorDetail?: PluginErrorDetail;
  /**
   * The conversation this reply is being written into.
   *
   * Informational, and safe to show a user or log. It is NOT a value to cache
   * and send back on a later call — see `sendChatMessage`'s `conversationId`
   * for why a stored id stops naming anything. Absent on a daemon older than
   * the one that added it, which is the normal reason to find it empty.
   */
  conversationId?: string;
}

/** Builder for UI contributions. */
export const UiContrib = {
  /** A user-placed widget in Astra's desktop grid. */
  widget(id: string, label: string, desktopWidget: DesktopWidget): UiContribution {
    return {id, label, slot: "desktop.widget", url: desktopWidget.formats[0]?.url ?? "", desktopWidget, transparent: true, pointerEvents: true};
  },
  /** Custom navigation page. */
  page(id: string, label: string, url: string, opts?: { iconSvg?: string }): UiContribution {
    return { id, slot: "page.custom", label, url, iconSvg: opts?.iconSvg, pointerEvents: true };
  },
  /**
   * Named slot contribution. In a section slot (`settings.custom`, `ai.custom`,
   * `voice.custom`) Astra draws the section: `label` is its heading, `iconSvg`
   * its mark in the page's section rail; leave `height` unset so the frame
   * follows the page.
   */
  slot(slot: string, url: string, opts?: { id?: string; label?: string; iconSvg?: string; width?: number; height?: number }): UiContribution {
    return { id: opts?.id || slot, slot, url, label: opts?.label, iconSvg: opts?.iconSvg, width: opts?.width, height: opts?.height, pointerEvents: true };
  },
  /** Fullscreen background effect (transparent, no pointer events). */
  effect(url: string, opts?: { audio?: boolean; id?: string }): UiContribution {
    const props: Record<string, string> = {};
    if (opts?.audio) props.audio = "true";
    return { id: opts?.id || "effect", slot: "background.behind", url, transparent: true, pointerEvents: false, props };
  },
  /** CSS selector injection. */
  inject(cssTarget: string, position: string, url: string, opts?: { id?: string; width?: number; height?: number }): UiContribution {
    return { id: opts?.id || "inject", cssTarget, position, url, width: opts?.width, height: opts?.height, pointerEvents: true };
  },
  /** Floating overlay (companion, mini-app). */
  overlay(id: string, url: string, opts?: { width?: number; height?: number }): UiContribution {
    return { id, slot: "overlay.floating", url, transparent: true, pointerEvents: true, width: opts?.width || 200, height: opts?.height || 200 };
  },
};

// ── Field builder ──

/** Builder for action/trigger field definitions. */
export const Field = {
  text(id: string, label: string, opts?: { placeholder?: string; default?: string; description?: string; conditions?: FieldDef["conditions"]; advanced?: boolean }): FieldDef {
    return { id, label, fieldType: "text", placeholder: opts?.placeholder, defaultValue: opts?.default, description: opts?.description, conditions: opts?.conditions, advanced: opts?.advanced };
  },
  textarea(id: string, label: string, opts?: { placeholder?: string; default?: string; description?: string; conditions?: FieldDef["conditions"]; advanced?: boolean }): FieldDef {
    return { id, label, fieldType: "textarea", placeholder: opts?.placeholder, defaultValue: opts?.default, description: opts?.description, conditions: opts?.conditions, advanced: opts?.advanced };
  },
  textareaWithVariables(id: string, label: string, opts?: { placeholder?: string; default?: string; description?: string; conditions?: FieldDef["conditions"]; advanced?: boolean }): FieldDef {
    return { id, label, fieldType: "textarea_with_variables", placeholder: opts?.placeholder, defaultValue: opts?.default, description: opts?.description, conditions: opts?.conditions, advanced: opts?.advanced };
  },
  dropdown(id: string, label: string, opts: { options: ([string, string] | string)[]; default?: string; description?: string; conditions?: FieldDef["conditions"]; advanced?: boolean }): FieldDef {
    const options = opts.options.map(o =>
      typeof o === "string" ? { value: o, label: o } : { value: o[0], label: o[1] }
    );
    return { id, label, fieldType: "dropdown", options, defaultValue: opts.default, description: opts.description, conditions: opts.conditions, advanced: opts.advanced };
  },
  number(id: string, label: string, opts?: { min?: number; max?: number; step?: number; default?: string; description?: string; conditions?: FieldDef["conditions"]; advanced?: boolean }): FieldDef {
    return {
      id, label, fieldType: "number",
      min: opts?.min, max: opts?.max, step: opts?.step,
      // Without these the daemon reads every bound as "unset" and renders an
      // unbounded input, because proto3 sends an absent double as 0.0.
      hasMin: opts?.min !== undefined, hasMax: opts?.max !== undefined, hasStep: opts?.step !== undefined,
      defaultValue: opts?.default, description: opts?.description, conditions: opts?.conditions,
      advanced: opts?.advanced,
    };
  },
  toggle(id: string, label: string, opts?: { default?: boolean; description?: string; conditions?: FieldDef["conditions"]; advanced?: boolean }): FieldDef {
    return { id, label, fieldType: "toggle", defaultValue: opts?.default ? "true" : "false", description: opts?.description, conditions: opts?.conditions, advanced: opts?.advanced };
  },
  condition(fieldId: string, operator: string, value: string = ""): NonNullable<FieldDef["conditions"]>[0] {
    return { fieldId, operator, value };
  },
};

// ── daemon events ────────────────────────────────────────────────────────────
//
// Most daemon events are `serde_json::to_string(&AstraEvent)`
// (astra-core/src/event.rs) with `#[serde(tag = "type", rename_all =
// "snake_case")]`: `rename_all` on an enum renames the VARIANTS — the value of
// `"type"` — and leaves each variant's fields exactly as declared, which is
// snake_case. The two `command_*` events are NOT: the daemon narrows them in
// `plugins::event_view::for_plugin`, writing the payload key by key, and two of
// the values it writes depend on WHO is reading. The keys are `command_id`,
// `command_name`, `trigger_type`, `run_id`, `fired_by`, and the types below are
// what `Plugin.dispatchEvent` produces from them.

/**
 * `state_changed`: the voice core moved between states — `stopped`, `ready`,
 * `listening`, `capturing`, `processing`, `speaking` or `error`. While the
 * microphone is on and waiting the core is in `listening`, not `ready`.
 *
 * **`previous === current` is not a transition.** It is the snapshot every
 * subscription opens with (and every reconnect again): where the core stands now.
 * Compare the two before acting on a change.
 *
 * The snapshot is from Astra 0.2.9; on 0.2.8 the stream starts silent — wait for
 * events.
 */
export interface StateChangedEvent {
  previous: string;
  current: string;
}

/**
 * `command_triggered`: a user command started.
 *
 * **The phrase that started it is not here, and there is nowhere for it to be.**
 * `trigger_text` was the utterance the user typed or spoke — or, for a plugin's
 * own fire, the whole payload it sent — and it went to every plugin declaring
 * `command_triggered`. The daemon removed the field from the event: asking to
 * hear that commands run is not asking to hear what the user said. What
 * replaces it is {@link CommandTriggeredEvent.triggerType} (which doorbell rang)
 * and {@link CommandTriggeredEvent.runId} (what came of it).
 */
export interface CommandTriggeredEvent {
  commandId: string;
  /**
   * The command's own name — **only for the plugin whose own `fireTrigger`
   * started this command.**
   *
   * A command's name is the user's own writing, so every other reader gets
   * `""`. The key is always present, which is why this is not optional: the
   * shape a plugin deserializes must not depend on who is reading it.
   */
  commandName: string;
  /**
   * Which doorbell rang — the trigger's DECLARED type, resolved off the entry
   * node, never the phrase that rang it.
   *
   * The daemon's built-in vocabulary is `text`, `hotkey`, `reminder`,
   * `calendar_event` and `schedule`; a plugin's own trigger is
   * `plugin__<id with '-' replaced by '_'>__<event>`.
   */
  triggerType: string;
  /**
   * The run this fire started, as a UUID string. Stable for the whole run, so a
   * plugin can correlate its own fire with what came of it.
   */
  runId: string;
  /**
   * The plugin whose own fire started this command — `null` for every other
   * reader, so this never enumerates the plugins installed on the machine.
   *
   * A non-null value is therefore exactly "this is the answer to MY fire".
   */
  firedBy: string | null;
}

/** `command_completed`: a user command finished. */
export interface CommandCompletedEvent {
  commandId: string;
  /**
   * **Always `""`.** Unlike `command_triggered`, this event carries nothing that
   * says whose fire it was, so there is no reader the daemon can safely give the
   * user's own writing to. Correlate by `commandId`, which is the same value the
   * matching `command_triggered` carried.
   */
  commandName: string;
  success: boolean;
}
