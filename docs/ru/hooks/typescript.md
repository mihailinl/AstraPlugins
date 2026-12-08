> Перевод. Источник истины — [docs/en](../../en/hooks/typescript.md); при расхождении верна английская версия. Английская страница сгенерирована `tools/parity/gen.py` из `spec/hooks.yaml`; эта переводная копия не генерируется автоматически и может отстать при изменении спецификации.

# TypeScript SDK — таблица хуков

Протокол **1**. Каждый хук, который может привязать Rust SDK, и делает ли
это. Сгенерировано из [`spec/hooks.yaml`](../../../spec/hooks.yaml);
межъязыковой обзор — [`parity.md`](../parity.md).

## PluginCapabilityService — демон → плагин

Вы их реализуете; демон их вызывает.

| RPC | Возможность | Обяз. | Поток | Статус | Что делает |
|---|---|---|---|---|---|
| `ListTools` | `tools` | обязателен | unary | stable | Схемы инструментов, которые этот плагин предлагает модели, читаются один раз при старте. |
| `CallTool` | `tools` | обязателен | unary | stable | Выполнить один вызов инструмента от имени модели и вернуть его результат. |
| `TtsSynthesize` | `tts` | обязателен | unary | stable | Синтезировать одно высказывание и вернуть весь буфер. |
| `TtsSynthesizeStream` | `tts` | опционален | server | stable | Синтезировать одно высказывание как поток чанков, для задержки первого звука. |
| `TtsListVoices` | `tts` | обязателен | unary | stable | Голоса, которые этот провайдер показывает в выборе настроек голоса. |
| `TtsGetConfigFields` | `tts` | опционален | unary | stable | Дополнительные поля настроек TTS, отрисовываемые DynamicField на странице голоса. |
| `TtsActivate` | `tts` | опционален | unary | stable | Доставить ключ контента лицензированного голоса для одноразовой привязки к машине. |
| `SttProcess` | `stt` | обязателен | bidi | stable | Аудио-чанки на входе, события транскрипта на выходе; несёт и одноразовый, и потоковый STT. |
| `SttGetLanguages` | `stt` | обязателен | unary | stable | Коды языков, которые принимает этот распознаватель. |
| `SttGetConfigFields` | `stt` | опционален | unary | stable | Дополнительные поля настроек STT, отрисовываемые DynamicField на странице голоса. |
| `SttLoad` | `stt` | опционален | unary | stable | Загрузить модель распознавателя, с путём, разрешённым демоном, и переключателем GPU. |
| `SttUnload` | `stt` | опционален | unary | stable | Выгрузить модель распознавателя, чтобы idle-unload реально освобождал VRAM. |
| `SttGetLoadState` | `stt` | опционален | unary | stable | Сообщить Loaded / NotLoaded / NotNeeded, чтобы демон мог управлять idle-unload. |
| `AiComplete` | `ai_provider` | обязателен | server | stable | Стримить завершение модели; единственный способ для плагина быть провайдером ИИ. |
| `AiGetModels` | `ai_provider` | опционален | unary | stable | Перечисляет модели, которые может запускать этот провайдер, и как каждую из них следует вести (её подсказки), для выбора модели в Astra. |
| `WebSearch` | `web_search` | обязателен | unary | stable | Answer one web search for the assistant's web_search tool, as a provider the user picks. |
| `ImageGenerate` | `image_provider` | обязателен | unary | stable | Рисует ОДНУ картинку для инструмента ассистента generate_image — как провайдер изображений, которого выбрал пользователь, или первым, пока плагин является AI-провайдером чата. |
| `ImageGetModels` | `image_provider` | опционален | unary | stable | Перечисляет модели изображений, которые предлагает этот провайдер, для выбора, и какие из них принимают картинки для редактирования. |
| `MusicSubscribe` | `music_provider` | required | server | stable | Report what the music services the plugin reaches are playing, as a stream of WHOLE snapshots the media hub merges into the player widget, the island and the AI media tools. |
| `MusicControl` | `music_provider` | required | unary | stable | Carry out one verb on one session: play, pause, next, previous, seek, like, unlike, shuffle, repeat, volume. |
| `MusicGetQueue` | `music_provider` | optional | unary | stable | List a session's queue around the playing item, for the widget's queue panel and the AI's get_music_queue. |
| `MusicSearch` | `music_provider` | optional | unary | stable | Search a service's catalogue; items carry the plugin's own reference, handed back to MusicPlay. |
| `MusicPlay` | `music_provider` | optional | unary | stable | Start, or queue next / at the end, an item or the first match for words — what the AI's play_music and the widget's search rows call. |
| `NativeWidgetSubscribe` | `native_widgets` | обязателен | server | stable | Отправлять деревья виджетов, которые плагин рисует на панели задач Astra и в острове, — строительные блоки GPUI в виде данных — потоком ЦЕЛЫХ наборов, по одному на каждое изменение. |
| `NativeWidgetAction` | `native_widgets` | опционален | unary | stable | Щелчок (без значения) или поворот колеса (значение: шаги колеса, + вверх) по одному из виджетов плагина, с именем on_click / on_wheel, которое дало его дерево. |
| `ExecuteAction` | `actions` | обязателен | unary | stable | Выполнить одно действие-шаг команды, добавленное этим плагином. |
| `GetPluginActionTypes` | `actions` | обязателен | unary | stable | Типы действий, которые этот плагин добавляет в редактор команд, читаются при старте. |
| `GetPluginTriggerTypes` | `triggers` | обязателен | unary | stable | Типы триггеров, которые этот плагин добавляет в редактор команд, читаются при старте. |
| `OnActiveTriggers` | `triggers` | опционален | unary | stable | Какие из типов триггеров этого плагина сейчас слушает команда. |
| `GetUiContributions` | `ui_contributions` | обязателен | unary | stable | Страницы, слоты, оверлеи и эффекты, которые этот плагин отрисовывает в окне Astra. |
| `CallFromUi` | `ui_contributions` | опционален | unary | stable | Вызов метода из собственного iframe плагина в его бэкенд. |
| `OnConfigChanged` | `core` | опционален | unary | stable | Пользователь сохранил новые настройки; вот весь конфиг как JSON. |
| `OnLanguageChanged` | `core` | опционален | unary | stable | Изменился язык интерфейса Astra; перерисуйте всё, что видит пользователь. |
| `Shutdown` | `core` | обязателен | unary | stable | Остановиться чисто; группа процессов убивается после льготного периода. |
| `HealthCheck` | `core` | обязателен | unary | stable | Проба живости, каждые 15 с. |

## PluginHostService — плагин → демон

Демон их реализует; вы их вызываете.

**Здесь одной возможности недостаточно.** Это вызовы, которые вы делаете в
демон, и демон отвечает на них исходя из *выданного* набора разрешений
(§5.6). Объявление возможности говорит, к какой функции относится вызов;
объявление разрешения — это то, на что соглашается пользователь. Плагин,
объявивший только возможность, получит `permission_denied` на машине
пользователя. `none` означает, что любой плагин может вызывать это всегда.

| RPC | Возможность | Разрешение | Обяз. | Поток | Статус | Что делает |
|---|---|---|---|---|---|---|
| `Register` | `core` | `none` | обязателен | unary | stable | Рукопожатие: предъявить токен запуска, получить токен сессии для этого плагина. |
| `GetPluginSelfConfig` | `core` | `none` | опционален | unary | stable | Прочитать собственные сохранённые настройки этого плагина. |
| `PluginLog` | `core` | `none` | опционален | unary | stable | Записать строку в буфер логов демона, который читает панель логов плагина. |
| `GetDaemonInfo` | `core` | `none` | опционален | unary | stable | Версия демона, состояние и порт gRPC. |
| `SetVariable` | `core` | `set_variable` | опционален | unary | stable | Опубликовать переменную, которую могут читать команды и другие плагины. |
| `SubscribeEvents` | `event_handlers` | `subscribe_events` | обязателен | server | stable | Отфильтрованный поток событий демона; вся возможность event_handlers. |
| `FireTrigger` | `triggers` | `fire_trigger` | обязателен | unary | stable | Запустить один из типов триггеров этого плагина и выполнить все слушающие команды. |
| `SendChatMessage` | `client` | `send_chat_message` | обязателен | server | stable | Отправить сообщение чата от имени этого плагина и стримить ответ ассистента обратно. |
| `PushToUi` | `ui_contributions` | `push_to_ui` | опционален | unary | stable | Отправить событие в собственные iframe этого плагина — обратный путь для CallFromUi. |
| `GetAiSettings` | `core` | `read_ai_settings` | optional | unary | stable | Провайдер, модель и адрес чата пользователя (но не ключ), чтобы плагину не приходилось читать файлы Astra. |
| `Speak` | `core` | `speak` | опционален | unary | stable | Произнести собственные слова плагина вслух голосом Astra; отвечает, когда они сказаны, остановлены или отклонены. |
| `StopSpeaking` | `core` | `speak` | опционален | unary | stable | Остановить всё, что этот плагин просил сказать, — звучащее и ждущее в очереди, — и ничего другого из того, что говорит Astra. |
| `GetUserIdentity` | `core` | `read_user_identity` | опционален | unary | stable | Псевдонимы этой установки и аккаунта, в который выполнен вход, созданные только для этого плагина; никогда не собственный id аккаунта, имя, email или серийный номер оборудования. |
| `RequestSettingsChange` | `core` | `request_settings_change` | опционален | unary | stable | Попросить человека изменить некоторые настройки Astra — только те, что может менять сам ассистент, — на карточке, на которую он отвечает; без его «Разрешить» ничего не меняется. |
| `ProposeCommand` | `core` | `propose_commands` | опционален | unary | stable | Предложить человеку сохранить одну переносимую команду под собственным ключом плагина; он сохраняет её только с листа Workshop в Astra, где видны все триггеры и шаги. |
| `SetThemeContribution` | `ui_contributions` | `set_theme_contribution` | опционален | unary | stable | Внести цвета, обои и шейдер в активную тему Astra. |

## Пробелы

Нет. TypeScript SDK привязывает каждый хук из спецификации.
