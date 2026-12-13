> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../../en/hooks/typescript.md) maßgeblich. Die englische Seite ist GENERIERT von `tools/parity/gen.py` aus `spec/hooks.yaml` — diese Übersetzung ist eine von Hand gepflegte Momentaufnahme davon, keine weitere generierte Kopie.

# TypeScript-SDK — Hook-Tabelle

Protokoll **1**. Jeder Hook, den das TypeScript-SDK binden kann, und ob
es das tut. Generiert aus [`spec/hooks.yaml`](../../../spec/hooks.yaml);
die sprachübergreifende Ansicht ist [`parity.md`](../parity.md).

## PluginCapabilityService — Daemon → Plugin

Diese implementierst du; der Daemon ruft sie auf.

| RPC | Capability | Erforderlich | Stream | Status | Was es tut |
|---|---|---|---|---|---|
| `ListTools` | `tools` | required | unary | stable | Die Tool-Schemas, die dieses Plugin dem Modell anbietet, einmal beim Start gelesen. |
| `CallTool` | `tools` | required | unary | stable | Führt einen Tool-Aufruf im Auftrag des Modells aus und gibt sein Ergebnis zurück. |
| `TtsSynthesize` | `tts` | required | unary | stable | Synthetisiert eine Äußerung und gibt den gesamten Puffer zurück. |
| `TtsSynthesizeStream` | `tts` | optional | server | stable | Synthetisiert eine Äußerung als Chunk-Stream, für niedrige First-Audio-Latenz. |
| `TtsListVoices` | `tts` | required | unary | stable | Die Stimmen, die dieser Provider im Voice-Settings-Picker anbietet. |
| `TtsGetConfigFields` | `tts` | optional | unary | stable | Zusätzliche TTS-Settings-Felder, gerendert von DynamicField auf der Voice-Seite. |
| `TtsActivate` | `tts` | optional | unary | stable | Liefert einen lizenzierten Voice-Content-Key zur einmaligen maschinengebundenen Versiegelung. |
| `SttProcess` | `stt` | required | bidi | stable | Audio-Chunks rein, Transkript-Events raus; trägt sowohl Einmal- als auch Streaming-STT. |
| `SttGetLanguages` | `stt` | required | unary | stable | Die Sprachcodes, die dieser Recognizer akzeptiert. |
| `SttGetConfigFields` | `stt` | optional | unary | stable | Zusätzliche STT-Settings-Felder, gerendert von DynamicField auf der Voice-Seite. |
| `SttLoad` | `stt` | optional | unary | stable | Lädt das Recognizer-Modell, mit vom Daemon aufgelöstem Pfad und GPU-Umschalter. |
| `SttUnload` | `stt` | optional | unary | stable | Entlädt das Recognizer-Modell, sodass Idle-Unload tatsächlich VRAM freigibt. |
| `SttGetLoadState` | `stt` | optional | unary | stable | Meldet Loaded / NotLoaded / NotNeeded, damit der Daemon Idle-Unload steuern kann. |
| `AiComplete` | `ai_provider` | required | server | stable | Streamt eine Model-Completion; der einzige Weg, wie ein Plugin ein AI-Provider sein kann. |
| `AiGetModels` | `ai_provider` | optional | unary | stable | Listet die Modelle, die dieser Provider ausführen kann, und wie jedes gefahren werden will (seine Hints), für Astras Modellauswahl. |
| `WebSearch` | `web_search` | required | unary | stable | Answer one web search for the assistant's web_search tool, as a provider the user picks. |
| `ImageGenerate` | `image_provider` | required | unary | stable | Zeichnet EIN Bild für das Werkzeug generate_image des Assistenten, als vom Nutzer gewählter Bild-Provider oder, zuerst, solange das Plugin der KI-Provider des Chats ist. |
| `ImageGetModels` | `image_provider` | optional | unary | stable | Listet die Bildmodelle, die dieser Provider anbietet, für die Auswahl, und welche davon Bilder zum Bearbeiten annehmen. |
| `MusicSubscribe` | `music_provider` | required | server | stable | Report what the music services the plugin reaches are playing, as a stream of WHOLE snapshots the media hub merges into the player widget, the island and the AI media tools. |
| `MusicControl` | `music_provider` | required | unary | stable | Carry out one verb on one session: play, pause, next, previous, seek, like, unlike, shuffle, repeat, volume. |
| `MusicGetQueue` | `music_provider` | optional | unary | stable | List a session's queue around the playing item, for the widget's queue panel and the AI's get_music_queue. |
| `MusicSearch` | `music_provider` | optional | unary | stable | Search a service's catalogue; items carry the plugin's own reference, handed back to MusicPlay. |
| `MusicPlay` | `music_provider` | optional | unary | stable | Start, or queue next / at the end, an item or the first match for words — what the AI's play_music and the widget's search rows call. |
| `NativeWidgetSubscribe` | `native_widgets` | required | server | stable | Sendet die Bäume der Widgets, die das Plugin auf Astras Taskleiste und der Insel zeichnet — GPUIs Bausteine als Daten — als Stream GANZER Mengen, eine bei jeder Änderung. |
| `NativeWidgetAction` | `native_widgets` | optional | unary | stable | Ein Klick (ohne Wert) oder eine Drehung des Mausrads (ein Wert: Rasten, + nach oben) auf einem der Widgets des Plugins, mit dem on_click- / on_wheel-Namen, den sein Baum vergab. |
| `ExecuteAction` | `actions` | required | unary | stable | Führt eine Command-Step-Action aus, die dieses Plugin beigesteuert hat. |
| `GetPluginActionTypes` | `actions` | required | unary | stable | Die Action-Typen, die dieses Plugin zum Befehlseditor hinzufügt, beim Start gelesen. |
| `GetPluginTriggerTypes` | `triggers` | required | unary | stable | Die Trigger-Typen, die dieses Plugin zum Befehlseditor hinzufügt, beim Start gelesen. |
| `OnActiveTriggers` | `triggers` | optional | unary | stable | Auf welche Trigger-Typen dieses Plugins ein Befehl gerade hört. |
| `GetUiContributions` | `ui_contributions` | required | unary | stable | Die Seiten, Slots, Overlays und Effekte, die dieses Plugin im Astra-Fenster rendert. |
| `CallFromUi` | `ui_contributions` | optional | unary | stable | Ein Methodenaufruf vom eigenen iframe dieses Plugins in sein Backend. |
| `OnConfigChanged` | `core` | optional | unary | stable | Der Nutzer hat neue Settings gespeichert; hier ist die gesamte Config als JSON. |
| `OnLanguageChanged` | `core` | optional | unary | stable | Die Astra-UI-Sprache hat sich geändert; render alles Nutzersichtbare neu. |
| `Shutdown` | `core` | required | unary | stable | Sauber stoppen; die Prozessgruppe wird nach der Frist getötet. |
| `HealthCheck` | `core` | required | unary | stable | Liveness-Probe, alle 15 s. |

## PluginHostService — Plugin → Daemon

Diese implementiert der Daemon; du rufst sie auf.

**Capability allein reicht hier nicht.** Das sind Aufrufe, die du in den
Daemon hinein tätigst, und der Daemon beantwortet sie aus der
*gewährten* Permission-Menge (§5.6). Die Capability zu deklarieren sagt,
zu welchem Feature der Aufruf gehört; die Permission zu deklarieren ist
das, wozu der Nutzer zustimmt. Ein Plugin, das nur die Capability
deklariert, bekommt auf der Maschine des Nutzers `permission_denied`.
`none` bedeutet, jedes Plugin darf es immer aufrufen.

| RPC | Capability | Permission | Erforderlich | Stream | Status | Was es tut |
|---|---|---|---|---|---|---|
| `Register` | `core` | `none` | required | unary | stable | Der Handshake: das Spawn-Token beweisen, das Plugin-eigene Session-Token erhalten. |
| `GetPluginSelfConfig` | `core` | `none` | optional | unary | stable | Die eigenen persistierten Settings dieses Plugins lesen. |
| `PluginLog` | `core` | `none` | optional | unary | stable | Eine Zeile in den Daemon-Log-Puffer schreiben, den das Log-Panel des Plugins liest. |
| `GetDaemonInfo` | `core` | `none` | optional | unary | stable | Daemon-Version, -Zustand und gRPC-Port. |
| `SetVariable` | `core` | `set_variable` | optional | unary | stable | Eine Variable veröffentlichen, die Befehle und andere Plugins lesen können. |
| `SubscribeEvents` | `event_handlers` | `subscribe_events` | required | server | stable | Der gefilterte Daemon-Event-Stream; die gesamte event_handlers-Capability. |
| `FireTrigger` | `triggers` | `fire_trigger` | required | unary | stable | Löst einen der Trigger-Typen dieses Plugins aus und führt aus, was für Befehle darauf hören. |
| `SendChatMessage` | `client` | `send_chat_message` | required | server | stable | Sendet eine Chat-Nachricht als dieses Plugin und streamt die Antwort des Assistenten zurück. |
| `PushToUi` | `ui_contributions` | `push_to_ui` | optional | unary | stable | Pusht ein Event in die eigenen iframes dieses Plugins — der Rückweg für CallFromUi. |
| `GetAiSettings` | `core` | `read_ai_settings` | optional | unary | stable | Chat-Provider, Modell und Endpunkt des Nutzers (nie ein Schlüssel), damit ein Plugin dafür nie Astras Dateien lesen muss. |
| `Speak` | `core` | `speak` | optional | unary | stable | Die eigenen Worte des Plugins mit Astras Stimme laut aussprechen; antwortet, sobald sie gesagt, angehalten oder abgelehnt wurden. |
| `StopSpeaking` | `core` | `speak` | optional | unary | stable | Alles anhalten, was dieses Plugin sagen lassen wollte — was gerade erklingt und was noch wartet —, und nichts anderes, was Astra sagt. |
| `GetUserIdentity` | `core` | `read_user_identity` | optional | unary | stable | Pseudonyme für diese Installation und das angemeldete Konto, nur für dieses Plugin erzeugt; nie die eigene ID des Kontos, ein Name, eine E-Mail-Adresse oder eine Hardware-Seriennummer. |
| `RequestSettingsChange` | `core` | `request_settings_change` | optional | unary | stable | Die Person bitten, einige Einstellungen von Astra zu ändern — nur die, die der Assistent selbst ändern darf — auf einer Karte, die sie beantwortet; ohne ihr Erlauben ändert sich nichts. |
| `ProposeCommand` | `core` | `propose_commands` | optional | unary | stable | Der Person einen portablen Befehl zum Behalten anbieten, unter dem eigenen Schlüssel dieses Plugins; sie behält ihn nur über das Workshop-Blatt von Astra, das jeden Auslöser und jeden Schritt zeigt. |
| `SetThemeContribution` | `ui_contributions` | `set_theme_contribution` | optional | unary | stable | Steuert Farben, Wallpaper und Shader zum aktiven Astra-Theme bei. |

## Lücken

Keine. Das TypeScript-SDK bindet jeden Hook in der Spezifikation.
</content>
