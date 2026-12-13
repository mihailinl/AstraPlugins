> Перевод. Источник истины — [docs/en](../../en/reference/parity.md); при расхождении верна английская версия. Английская страница сгенерирована `tools/parity/gen.py` из `spec/hooks.yaml`; эта переводная копия не генерируется автоматически и может отстать при изменении спецификации.

# Паритет хуков

Протокол **1** · **51** хуков · источник истины [`spec/hooks.yaml`](../../../spec/hooks.yaml).

*Хук* — это один RPC на одном из двух обращённых к плагину сервисов.
`PluginCapabilityService` работает **демон → плагин**: ваш плагин его
обслуживает, а демон в него вызывает. `PluginHostService` работает **плагин
→ демон**: демон его обслуживает, а ваш плагин из него вызывает наружу.
`PluginService` здесь не показан — демон обслуживает его для интерфейса
Astra, и ни один плагин его никогда не трогает.

| Колонка | Значение |
|---|---|
| **Capability** | Ключ `[capabilities]` в `plugin.toml`, к которому относится этот хук, или `core` для хуков, которые есть у каждого плагина. |
| **Permission** | Только для `PluginHostService`. Ключ `[permissions]`, которым демон закрывает вызов (§5.6), или `none`, если любой плагин может вызывать его всегда. **Это не тот же вопрос, что Capability:** возможность говорит, частью какой функции является вызов, разрешение — это то, на что согласился пользователь, а демон отвечает исходя из *выданного* набора разрешений. Проверяется против `HOST_RPC_PERMISSIONS` демона правилом R6. |
| **Req** | `required` — возможность не работает без хука. `optional` — демон продолжает работу, когда его нет. |
| **Routing** | `live` — демон реально его вызывает, и точка вызова названа. `unrouted` — объявлен в proto, никем не вызывается. `deprecated` — выводится из обращения. |
| **Точка вызова демона** | Файл, из которого демон вызывает этот хук, или **нет**, если его не вызывает никто. Номер строки здесь намеренно не печатается. Он живёт в `spec/hooks.yaml`, где правило R5 сверяет его с настоящей точкой вызова, а `--fix-provenance` переставляет его заново; на странице его не проверяет ничто, он гниёт с каждым коммитом демона, и сгнивший указатель читается ровно так же, как верный — один из них успел съехать на точку вызова другого rpc, и этого никто не заметил. Ищите в названном здесь файле имя rpc в snake_case. |
| `stable` | SDK привязывает этот rpc к обработчику, который реально работает — проверено против его исходника правилом R1 `tools/parity/check.py`, которое разрешает цель диспетчеризации (`.bind(this)` в TypeScript, метод сервисёра в Python, `async fn` в Rust) и читает *именно это* тело. Достигает ли привязка чего-либо, когда через неё прогоняют реальный процесс плагина, — это вопрос правила R7, а не R1. |
| `planned` | Зафиксировано, но не выпущено. Дата — это дедлайн отсрочки; правило R4 роняет сборку, как только он проходит. |
| `n/a` | Не реализовано и не зафиксировано. Зарегистрированный обработчик, чьё тело отвечает только `UNIMPLEMENTED`, считается `n/a`, потому что на проводе это *и есть* отсутствующий хук — R1 читает тело обработчика ровно для этого. |

## Находки

Выведены из строк ниже, а не написаны вручную. Каждая — это то, как код
автора плагина ломается сегодня.

1. **`TtsSynthesizeStream` не маршрутизирован.** Proto его объявляет, и
   точки вызова у демона не существует — тем не менее он привязан в Rust,
   Python, TypeScript. Либо подключите его, либо выведите из обращения;
   сегодня это обещание, которое демон не выполняет.
2. **`TtsActivate` не маршрутизирован.** Proto его объявляет, и
   точки вызова у демона не существует — тем не менее он привязан в Rust,
   Python, TypeScript. Либо подключите его, либо выведите из обращения;
   сегодня это обещание, которое демон не выполняет.

## PluginCapabilityService — демон → плагин

| RPC | Capability | Req | Routing | Stream | Rust | Python | TypeScript | Точка вызова демона |
|---|---|---|---|---|---|---|---|---|
| `ListTools` | `tools` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `CallTool` | `tools` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `TtsSynthesize` | `tts` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `TtsSynthesizeStream` | `tts` | optional | unrouted | server | stable | stable | stable | **нет** |
| `TtsListVoices` | `tts` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `TtsGetConfigFields` | `tts` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `TtsActivate` | `tts` | optional | unrouted | unary | stable | stable | stable | **нет** |
| `SttProcess` | `stt` | required | live | bidi | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttGetLanguages` | `stt` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttGetConfigFields` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttLoad` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttUnload` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttGetLoadState` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `AiComplete` | `ai_provider` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/capability_bridge.rs` |
| `AiGetModels` | `ai_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `WebSearch` | `web_search` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `ImageGenerate` | `image_provider` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `ImageGetModels` | `image_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `MusicSubscribe` | `music_provider` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicControl` | `music_provider` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicGetQueue` | `music_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicSearch` | `music_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicPlay` | `music_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `NativeWidgetSubscribe` | `native_widgets` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/manager/native_widgets.rs` |
| `NativeWidgetAction` | `native_widgets` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/native_widgets.rs` |
| `ExecuteAction` | `actions` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `GetPluginActionTypes` | `actions` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `GetPluginTriggerTypes` | `triggers` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `OnActiveTriggers` | `triggers` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `GetUiContributions` | `ui_contributions` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `CallFromUi` | `ui_contributions` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/ui_surface.rs` |
| `OnConfigChanged` | `core` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/ui_surface.rs` |
| `OnLanguageChanged` | `core` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/ui_surface.rs` |
| `Shutdown` | `core` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/instance.rs` |
| `HealthCheck` | `core` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/health.rs` |

## PluginHostService — плагин → демон

| RPC | Capability | Permission | Req | Routing | Stream | Rust | Python | TypeScript | Точка вызова демона |
|---|---|---|---|---|---|---|---|---|---|
| `Register` | `core` | `none` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetPluginSelfConfig` | `core` | `none` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `PluginLog` | `core` | `none` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetDaemonInfo` | `core` | `none` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SetVariable` | `core` | `set_variable` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SubscribeEvents` | `event_handlers` | `subscribe_events` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `FireTrigger` | `triggers` | `fire_trigger` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SendChatMessage` | `client` | `send_chat_message` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `PushToUi` | `ui_contributions` | `push_to_ui` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetAiSettings` | `core` | `read_ai_settings` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `Speak` | `core` | `speak` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `StopSpeaking` | `core` | `speak` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetUserIdentity` | `core` | `read_user_identity` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `RequestSettingsChange` | `core` | `request_settings_change` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `ProposeCommand` | `core` | `propose_commands` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SetThemeContribution` | `ui_contributions` | `set_theme_contribution` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |

## Готовность возможностей

Может ли плагин, написанный на этом языке, вообще реализовать эту
возможность сегодня?

| Возможность | Rust | Python | TypeScript |
|---|---|---|---|
| `tools` | да | да | да |
| `tts` | да | да | да |
| `stt` | да | да | да |
| `ai_provider` | да | да | да |
| `web_search` | да | да | да |
| `image_provider` | да | да | да |
| `music_provider` | yes | yes | yes |
| `native_widgets` | да | да | да |
| `actions` | да | да | да |
| `triggers` | да | да | да |
| `ui_contributions` | да | да | да |
| `core` | да | да | да |
| `event_handlers` | да | да | да |
| `client` | да | да | да |

## Покрытие проверкой соответствия

33 входящих хука, которые обязан упражнять прогон проверки соответствия —
каждый хук `демон → плагин`, который демон реально вызывает.
`astra-plugin test` вызывает каждый из них, подразумеваемый объявленными
возможностями плагина, и проверяет отсутствие `UNIMPLEMENTED` для
`required`; `optional`-хуки освобождены от этого, потому что
`Unimplemented → хука нет` — это контракт прямой совместимости, а иначе
заготовка, объявляющая всё подряд, была бы неотличима от сломанного
плагина. Машиночитаемая копия:
[`spec/generated/conformance.json`](../../../spec/generated/conformance.json).

| RPC | Capability | Req | Stream | Фаза |
|---|---|---|---|---|
| `ListTools` | `tools` | required | unary | probe |
| `CallTool` | `tools` | required | unary | probe |
| `TtsSynthesize` | `tts` | required | unary | probe |
| `TtsListVoices` | `tts` | required | unary | probe |
| `TtsGetConfigFields` | `tts` | optional | unary | probe |
| `SttProcess` | `stt` | required | bidi | probe |
| `SttGetLanguages` | `stt` | required | unary | probe |
| `SttGetConfigFields` | `stt` | optional | unary | probe |
| `SttLoad` | `stt` | optional | unary | probe |
| `SttUnload` | `stt` | optional | unary | probe |
| `SttGetLoadState` | `stt` | optional | unary | probe |
| `AiComplete` | `ai_provider` | required | server | probe |
| `AiGetModels` | `ai_provider` | optional | unary | probe |
| `WebSearch` | `web_search` | required | unary | probe |
| `ImageGenerate` | `image_provider` | required | unary | probe |
| `ImageGetModels` | `image_provider` | optional | unary | probe |
| `MusicSubscribe` | `music_provider` | required | server | probe |
| `MusicControl` | `music_provider` | required | unary | probe |
| `MusicGetQueue` | `music_provider` | optional | unary | probe |
| `MusicSearch` | `music_provider` | optional | unary | probe |
| `MusicPlay` | `music_provider` | optional | unary | probe |
| `NativeWidgetSubscribe` | `native_widgets` | required | server | probe |
| `NativeWidgetAction` | `native_widgets` | optional | unary | probe |
| `ExecuteAction` | `actions` | required | unary | probe |
| `GetPluginActionTypes` | `actions` | required | unary | probe |
| `GetPluginTriggerTypes` | `triggers` | required | unary | probe |
| `OnActiveTriggers` | `triggers` | optional | unary | probe |
| `GetUiContributions` | `ui_contributions` | required | unary | probe |
| `CallFromUi` | `ui_contributions` | optional | unary | probe |
| `OnConfigChanged` | `core` | optional | unary | probe |
| `OnLanguageChanged` | `core` | optional | unary | probe |
| `HealthCheck` | `core` | required | unary | probe |
| `Shutdown` | `core` | required | unary | teardown |

## Заметки

- **`TtsSynthesizeStream`** — Синтезировать одно высказывание как поток чанков, для задержки первого звука. НАХОДКА: точки вызова у демона в astra-rs не существует. Все три SDK теперь его обслуживают, и никто его не вызывает — расхождение, для отлова которого существует этот файл, исчезло, а немаршрутизированный rpc — нет.
- **`TtsGetConfigFields`** — Дополнительные поля настроек TTS, отрисовываемые DynamicField на странице голоса. Маршрутизируется через хелпер демона `optional_hook` (manager/voice.rs:450), так что UNIMPLEMENTED значит «отсутствует», а настоящий сбой остаётся сбоем.
- **`TtsActivate`** — Доставить ключ контента лицензированного голоса для одноразовой привязки к машине. НАХОДКА: точки вызова у демона нет с тех пор, как Astra 3f17e58c6 (2026-12-12) убрала активацию лицензированного голоса (vox_activation.rs и её вызов в manager/voice.rs). Rpc остаётся в proto, и SDK по-прежнему его обслуживают; никто его не вызывает.
- **`SttProcess`** — Аудио-чанки на входе, события транскрипта на выходе; несёт и одноразовый, и потоковый STT. Также вживую управляется в manager/voice.rs:342. Ёмкость канала на обоих концах — spec/limits.yaml:stt_audio_channel_capacity.
- **`SttLoad`** — Загрузить модель распознавателя, с путём, разрешённым демоном, и переключателем GPU. manager/voice.rs:488 маршрутизирует его через `optional_hook`, поэтому он опционален.
- **`SttGetLoadState`** — Сообщить Loaded / NotLoaded / NotNeeded, чтобы демон мог управлять idle-unload. manager/voice.rs:530 отображает отсутствующий хук в NotNeeded, что и было поведением до появления хука.
- **`AiComplete`** — Стримить завершение модели; единственный способ для плагина быть провайдером ИИ. Python и TypeScript привязывают его как асинхронный генератор; Rust — как серверный поток, питаемый каналом, который ждёт первый чанк, прежде чем открыть ответ, так что непереопределённый хук всё равно может ответить UNIMPLEMENTED. Все три SDK привязывают его начиная с 5.4, так что `ai_provider` реализуем на любом языке.
- **`AiGetModels`** — Перечисляет модели, которые может запускать этот провайдер, и как каждую из них следует вести (её подсказки), для выбора модели в Astra. Запрашивается при запуске плагина вместе с остальными его определениями и снова, когда обновляется страница ИИ; UNIMPLEMENTED или ошибка означают «списка нет». Выбранная модель приходит в поле `model` запроса AiComplete, пустое значение означает `default_model`. `hints` модели (иначе `provider_hints` списка) меняют только ходы Astra на этой модели и только в демоне, собранном с `plugin-provider-slots`; плагин, заявивший `accepts_images`, должен принимать сообщения до 64 МиБ — capability-сервер каждого SDK это делает.
- **`NativeWidgetSubscribe`** — Отправлять деревья виджетов, которые плагин рисует на панели задач Astra и в острове, — строительные блоки GPUI в виде данных — потоком ЦЕЛЫХ наборов, по одному на каждое изменение. SDK сам обслуживает этот поток из того, что публикует плагин (NativeWidgetPublisher): последний набор сразу, затем при каждой публикации. Astra проверяет каждый виджет по [[native_widgets]] манифеста и пределам словаря, целиком отклоняет нарушивший правило и пишет причину в лог плагина.
- **`NativeWidgetAction`** — Щелчок (без значения) или поворот колеса (значение: шаги колеса, + вверх) по одному из виджетов плагина, с именем on_click / on_wheel, которое дало его дерево. Приходит только действие, которое текущие деревья виджета предлагают для этого жеста; `flyout` не приходит никогда (Astra сама открывает дерево flyout).
- **`OnActiveTriggers`** — Какие из типов триггеров этого плагина сейчас слушает команда. manager/capabilities.rs:438 маршрутизирует его через `optional_hook`.
- **`OnLanguageChanged`** — Изменился язык интерфейса Astra; перерисуйте всё, что видит пользователь. manager/ui_surface.rs:352 маршрутизирует его через `optional_hook`.
- **`Shutdown`** — Остановиться чисто; группа процессов убивается после льготного периода. Отсрочка — spec/limits.yaml:plugin_stop_grace_secs. Ответьте, затем выйдите.
- **`HealthCheck`** — Проба живости, каждые 15 с. Обязателен в самом сильном смысле: этот хук НЕ маршрутизируется через `optional_hook`, так что любая ошибка — включая UNIMPLEMENTED — помечает плагин мёртвым (manager/health.rs:337).
- **`Register`** — Рукопожатие: предъявить токен запуска, получить токен сессии для этого плагина. Единственный путь, освобождённый от перехватчика авторизации. Каждый последующий rpc хоста обязан нести возвращённый токен как x-session-token.
- **`SendChatMessage`** — Отправить сообщение чата от имени этого плагина и стримить ответ ассистента обратно. Токен сессии ограничен PluginHostService, так что путь DaemonClient/ChatService, на который раньше указывали авторов SDK, — permission_denied — этот rpc единственный рабочий путь. Привязан во всех трёх SDK начиная с 5.4.
- **`PushToUi`** — Отправить событие в собственные iframe этого плагина — обратный путь для CallFromUi. Теперь привязан во всех трёх. У Python три релиза был CallFromUi и не было PushToUi, так что Python UI-плагин можно было вызвать, но он не мог ответить асинхронно.
- **`GetAiSettings`** — Провайдер, модель и адрес чата пользователя (но не ключ), чтобы плагину не приходилось читать файлы Astra. Astra старше 2026-11-10 отвечает UNIMPLEMENTED; сохранённый адрес читается как openai_compatible, собственный сервис Astra — как astra без URL.
- **`Speak`** — Произнести собственные слова плагина вслух голосом Astra; отвечает, когда они сказаны, остановлены или отклонены. speak высокорисковое (свой чекбокс согласия). Нужны аккаунт с доступом к Astra и включённая озвучка ответов у человека. Не больше 300 символов, иначе отказ, текст никогда не обрезается (spec/limits.yaml:speak_text_max_chars); 450 символов речи разом, затем 3 в секунду, сверх этого NOT_SPOKEN несёт RATE_LIMITED и retry_after_ms. STOPPED — не ошибка. Astra старше 2026-11-12 отвечает UNIMPLEMENTED.
- **`StopSpeaking`** — Остановить всё, что этот плагин просил сказать, — звучащее и ждущее в очереди, — и ничего другого из того, что говорит Astra. Закрыт разрешением speak — единственным, которое делят два RPC хоста; разрешён независимо от того, выполнен ли вход. Каждый прерванный им Speak отвечает STOPPED.
- **`GetUserIdentity`** — Псевдонимы этой установки и аккаунта, в который выполнен вход, созданные только для этого плагина; никогда не собственный id аккаунта, имя, email или серийный номер оборудования. account_id пуст, если не authorized, и одинаков на каждом устройстве, где человек входит; то же значение приходит как account_id в событиях auth_changed этого плагина. Astra старше 2026-11-12 отвечает UNIMPLEMENTED.
- **`RequestSettingsChange`** — Попросить человека изменить некоторые настройки Astra — только те, что может менять сам ассистент, — на карточке, на которую он отвечает; без его «Разрешить» ничего не меняется. Нужны аккаунт с доступом к Astra и Astra, собранная с функцией сборки plugin-requests (иначе REFUSED с кодом not_compiled). От 1 до 8 изменений, каждый путь один раз, все или ни одного, и причина не длиннее 140 символов, иначе отказ, текст никогда не обрезается (spec/limits.yaml:settings_change_max_changes, settings_change_reason_max_chars). Одна карточка на плагин за раз (второй запрос, пока карточка открыта, — busy); всплеск из 2 запросов, затем 1 в 120 с (rate_limited с retry_after_ms). Отвечает APPLIED, UNCHANGED (никого не спрашивали), DECLINED (также для настройки, от которой человек уже отказался, пока она не изменится другим путём или Astra не перезапустится), TIMED_OUT или REFUSED с кодом; никогда не текущее значение. Вызов длится, пока человек не ответит или карточка не истечёт. Astra старше 2026-11-13 отвечает UNIMPLEMENTED.
- **`ProposeCommand`** — Предложить человеку сохранить одну переносимую команду под собственным ключом плагина; он сохраняет её только с листа Workshop в Astra, где видны все триггеры и шаги. propose_commands — высокий риск (свой флажок согласия): сохранённая команда выполняется позже, по своим триггерам, как собственная команда человека — её шаги, включая встроенные вроде shell-команды, выполняются без повторного вопроса. Нужны аккаунт с доступом к Astra и Astra, собранная с функцией сборки plugin-requests (иначе REFUSED с кодом not_compiled; у Astra старше 2026-11-13 вызов завершается ошибкой UNIMPLEMENTED). Ключ — от 1 до 64 символов из a-z A-Z 0-9 . _ -, и тот же ключ, предложенный снова, обновляет ту же команду; команда — не больше 1 МиБ переносимого JSON, её читает собственный читатель Workshop (локальные поля отбрасываются), и она может использовать встроенные действия и триггеры Astra и собственные — этого плагина, но никогда чужого плагина (foreign_plugin); причина не длиннее 140 символов, иначе отказ, текст никогда не обрезается (spec/limits.yaml:propose_command_max_bytes, propose_command_reason_max_chars). Одна карточка на плагин за раз (второе предложение, пока карточка открыта, — busy); всплеск из 2 предложений, затем 1 в 120 с (rate_limited с retry_after_ms). Отвечает SAVED (enabled: включена ли команда после сохранения), UNCHANGED (то, что сохранено под ключом, пришло именно из этого предложения — и после того, как человек его отредактировал; никого не спрашивали), DECLINED (также для именно этой команды, от которой уже отказались, пока Astra не перезапустится), TIMED_OUT или REFUSED с кодом. Вызов длится, пока человек не ответит или карточка не истечёт.
- **`SetThemeContribution`** — Внести цвета, обои и шейдер в активную тему Astra. Фаза 4 классифицирует его как высокорисковый и отклоняет ниже уровня 1, так что привязка без выданного разрешения — это permission_denied, а не перекрашенная тема. Привязан во всех трёх SDK начиная с 5.4.
