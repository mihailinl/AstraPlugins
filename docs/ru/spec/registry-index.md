# Подписанные документы реестра — нормативная спецификация

> Перевод. Источник истины — [docs/en](../../en/spec/registry-index.md); при расхождении верна английская версия.

**Статус:** нормативно для форматов документов и правил верификации.
**В силе:** цепочка подписи, описанная здесь, специфицирована,
реализована на обоих концах и заякорена от начала до конца — см. §0.1, прежде чем
полагаться на любое предложение в этом файле как на гарантию безопасности.

Четыре документа, три схемы, одна конструкция подписи:

| документ | строка схемы | подписан | копия в этом репозитории |
|---|---|---|---|
| `root.json` | `astra.registry.root/1` | **ничем** — это транскрипт ключей, вкомпилированных в Astra | `astra-registry/registry/v1/root.json` |
| `trust.json` | `astra.registry.trust/1` | **корневым** ключом | публикуется рядом с каталогом |
| `index.json` | `astra.registry.index/1` | **ключом индекса**, которому делегирует `trust.json` | `astra-registry/registry/v1/index.json` |
| `revocations.json` | `astra.registry.revocations/1` | тем же ключом индекса | `astra-registry/registry/v1/revocations.json` |

Слова требований — в духе RFC 2119.

---

## 0. На что эта цепочка отвечает, а на что нет

Она отвечает: *это ли тот каталог, который опубликовал реестр Astra,
актуален ли он, и не отозвано ли в нём что-либо?* Это единственное, что
делает закешированную запись безопасной для установки, потому что запись
закрепляет дайджест артефакта, а дайджест не истекает.

Она **не** отвечает на вопрос *кто собрал плагин*. Это делает аттестация
сборки GitHub, проверяемая ботом реестра при приёме (§7), никогда не
демоном. То, что держит демон, — это *утверждение* реестра об авторе,
закреплённое при первой установке (TOFU) и привязанное к URL загрузки —
см. §7.3. Текст интерфейса обязан говорить «тот же автор, что и раньше», а
не «верифицированная сборка».

### 0.1 Где сейчас цепочка — прочтите это в первую очередь

* `astra-registry/registry/v1/root.json` несёт `"status": "provisioned"` и
  два ключа Ed25519. Церемония в `astra-registry/SECURITY.md` §4
  (`tools/keygen-root.sh`) прошла офлайн 2026-08-11.
* `PRODUCTION_ROOT_KEYS` `astra-daemon` перечисляет те же два. Копия в
  реестре публична, чтобы третья сторона могла их прочитать без разборки
  бинарника, и чтобы расхождение между двумя было заметно; приватные
  половины никогда не были на сетевой машине.
* **Корневой ключ не подписывает каталог.** Он подписывает `trust.json`,
  который делегирует ключу подписи индекса. **Этот документ теперь
  подписан.** `registry/v1/trust.json` верифицируется под
  `astra-root-2026a`, делегирует ключу подписи индекса
  `astra-index-2026a`, и называет коммиты переиспользуемого
  workflow, которые бот примет в аттестации сборки — их два с тех пор, как
  тег переехал 2026-08-19: то, на что указывает `plugin-release/v1`, и то,
  на что он указывал раньше. Собственная команда реестра `node
  tools/sign-trust.mjs --verify registry/v1/trust.json` печатает все три
  факта. Так что `E_TRUST_UNPROVISIONED` больше не срабатывает при
  приёме.
* **Каталог, который получают клиенты, подписан этим ключом.** С 2026-09-20
  подписыватель реестра (`astra-registry/.github/workflows/sign.yml`) —
  единственный издатель того, что читают клиенты. Он подписывает `index.json`
  и `revocations.json` ключом `astra-index-2026a`, фиксирует их в ветке
  `signed` и выкладывает документы этой ветки на Pages. Проверено 2026-09-24:
  `index.json`, который отдаёт Pages, верифицируется под `astra-index-2026a`
  против `trust.json`, отдаваемого рядом с ним, на серийном номере 52.
  `classify_signature` в демоне разделяет два способа, которыми каталог всё
  ещё может прийти неподписанным: `NoTrustAnchor` значит, что до сборки не
  дошёл верифицированный `trust.json`, то есть нечем проверять подпись;
  `NoSignatures` значит, что якорь доверия на месте, а сам каталог не несёт
  ни одной подписи.
* Копии, зафиксированные в `main` реестра, — `registry/v1/index.json` и
  `registry/v1/revocations.json` — несут `"signatures": []` намеренно:
  «неподписано», сказанное вслух, там, где отсутствующий член нельзя было бы
  отличить от вырезанного. Ни один клиент их не читает; подписанные копии
  лежат в `signed` и на Pages.
* **Список отзыва, который отдаёт Pages, тоже подписан** — с коммита
  astra-registry `654b942` (2026-10-05), добавившего
  `policy/pages-withdrawal-list.json`. Поскольку `verify_revocations_document`
  строгая (§6.4), демон остаётся в `RevocationFreshness::NotEnforced` лишь до
  тех пор, пока хотя бы раз не получит список, валидный по подписи. С этого
  момента он применяет отзыв, к нему относится 7-дневная блокировка из §5.5,
  и обратно он не разоружается.

Всё ниже описывает формат и алгоритм, и ничто из этого не изменилось, когда
приземлилось последнее звено. Церемония корня прошла, делегирование
подписано, а `index.json`, который получают клиенты, несёт подпись в массиве
`signatures`, так что половина цепочки, относящаяся к каталогу, несёт вес на
машине пользователя, как и половина списка отзыва: Pages отдаёт подписанный
список.

## 1. Конверт

Каждый подписанный документ имеет одну и ту же внешнюю форму:

```json
{
  "$comment": "…free text…",
  "signed":     { "schema": "…", "serial": 1, "…": "…" },
  "signatures": [ { "key_id": "astra-reg-2026a", "sig": "<base64, 88 chars>" } ]
}
```

* **Аутентифицирован только `signed`.** Ничто вне него не может читаться
  как факт — ни `$comment`, ни строки `key_id`, ни сама форма списка
  подписей.
* `sig` — это base64 сырой **64-байтной подписи Ed25519**. Схема индекса
  закрепляет написание: `^[A-Za-z0-9+/]{86}==$`.
* `key_id` — это **подсказка** для логирования и выбора ключа. Верификатор
  **ОБЯЗАН** пробовать каждый доверенный ключ против каждой предложенной
  подписи и **ОБЯЗАН** сообщать `key_id` ключа, который реально
  верифицировал, никогда не тот, что заявил документ. Документ, лгущий о
  том, кто его подписал, всё равно верифицируется, если это сделал
  доверенный ключ, и никогда не верифицируется из-за того, что назвал
  правильный ключ.
* Пустой массив `signatures` означает неподписанность. Это не форма
  ошибки; это состояние до церемонии и состояние любого написанного
  вручную локального каталога.

## 2. Входные данные подписи

```
digest = SHA-256( domain ‖ 0x00 ‖ JCS(signed) )
sig    = Ed25519(private_key, digest)
```

* `domain` — это строка схемы документа: `astra.registry.trust/1`,
  `astra.registry.index/1`, или `astra.registry.revocations/1`.
* **Верификатор берёт `domain` из своей собственной константы, никогда
  из члена `schema` файла, который читает.** Иначе подпись над
  `trust.json` была бы воспроизводима как подпись над `index.json`
  редактированием одной строки — и любой, кто мог бы получить подпись на
  один каталог, мог бы затем опубликовать *пустой* список отзыва и
  выключить механизм.
* `0x00` — это то, что не даёт домену, являющемуся префиксом другого,
  столкнуться с ним.
* Верификация Ed25519 **СЛЕДУЕТ** быть строгой (`ed25519_dalek::verify_strict`,
  или эквивалент): отклонять публичные ключи низкого порядка и податливые
  кодировки, которые принимает разрешительный верификатор.
* Подпись — над дайджестом SHA-256, переданным в Ed25519 как обычное
  сообщение. Не включайте никакой режим «предварительного хеширования»;
  Ed25519 хеширует внутри, и эта конструкция подаёт ему 32 байта.

Оба конца этого существуют и согласны через тест:
`astra-registry/bot/lib/sign.mjs` (`signingDigest`, `signEnvelope`,
`verifyEnvelope`) и `astra-daemon/src/plugins/trust.rs` (`signing_digest`,
`verify_envelope`). `astra-registry/bot/fixtures/index/` держит документ,
произведённый JavaScript-подписчиком, который Rust-верификатор сверяет
побайтово, так что ни один не может разойтись без красной сборки.

## 3. Канонизация (профиль JCS)

`JCS(signed)` — это каноничный JSON по RFC 8785, с одним намеренным
сужением.

* **Ключи объекта отсортированы по единице кода UTF-16** (RFC 8785 §3.2.3).
  Это то, что делает `Array.prototype.sort()` JavaScript по умолчанию, а
  Rust-сторона выписывает это явно (`a.encode_utf16().cmp(b.encode_utf16())`),
  а не полагается на байтовый порядок. Для чисто ASCII-ключей эти два
  порядка совпадают; выше BMP — нет.
* **Без незначащих пробелов.** Компактная форма.
* **Строки** экранируются так, как требует RFC 8785 §3.2.2.2: экранировать
  `"`, `\` и управляющие символы C0 (короткими формами, где они есть),
  оставлять `/` и весь не-ASCII как буквальный UTF-8.
* **Числа ОБЯЗАНЫ быть целыми в диапазоне ±(2^53 − 1)** —
  `Number.MAX_SAFE_INTEGER` JavaScript. Обе реализации **отказываются**
  от чего-либо ещё, а не реализуют канонизацию чисел с плавающей точкой
  из §3.2.2. Реестр выдаёт только целые числа (`serial`, `size`,
  `protocol`), и реализация, реализовавшая §3.2.2 *почти* верно,
  производит подписи, верифицирующиеся с одной стороны и нет с другой.
  `1.0` и `1` — одно и то же число JSON, и оба сериализуются как `1`.
* **Дублирующиеся ключи объекта ОБЯЗАНЫ отклоняться при разборе**, а не
  разрешаться (RFC 8785 §3.1). `{"a":1,"a":2}` означает две вещи, а
  подписанный документ должен означать одну. Хвостовые байты после
  документа отклоняются по той же причине.
* Членов, чьё значение `undefined`, не существует; в JSON такого нет.
  (Сериализатор реестра их отбрасывает; JSON-парсер никогда такого не
  производит.)

Красиво отформатированный файл, зафиксированный в репозитории, произведён
*тем же* сериализатором (`stableStringify`) с тем же порядком ключей, так
что рецензент, читающий дифф, читает байты, которые подписываются, с
точностью до пробелов.

## 4. Ключи, делегирование и ротация

### 4.1 Корни

* Ed25519. Публичные половины **вкомпилированы в Astra**, base64 сырых
  32 байт.
* **Два слота**, сгенерированные на одной офлайн-церемонии: один
  `Active`, один `Reserve`, который никогда не используется, пока корень
  не придётся заменить. Оба поставляются с первого дня, так что замена
  корня — это подпись, а не день поломки.
* Корень подписывает **только `trust.json` и ничего больше**. Подпись
  корня никогда не появляется на `index.json`, на `revocations.json`, или
  на бандле.
* `root.json` — это транскрипт, не полномочие: он неподписан намеренно —
  самоподписанный корневой документ не доказывает ничего, чего уже не
  доказывает вкомпилированный ключ. Он существует, чтобы можно было
  сравнить две копии. `fingerprint_sha256` каждой записи — это SHA-256
  над сырым 32-байтным публичным ключом, hex в нижнем регистре; то же
  значение печатает `tools/keygen-root.sh` и логирует демон, когда подпись
  корня верифицируется.
* Тестовые корни существуют (`astra-registry/tools/testkeys/`, приватные
  половины зафиксированы намеренно, `key_id` с префиксом
  `TEST-ONLY-DO-NOT-TRUST-`). Демон может вкомпилировать их только за
  недефолтной фичей `insecure-test-trust-roots` **в debug-профиле**; просьба
  об этом в release-профиле — это `compile_error!`.

### 4.2 `trust.json`

```json
{ "signed": {
    "schema": "astra.registry.trust/1",
    "serial": 3,
    "issued_at": "2026-08-01T00:00:00Z",
    "expires_at": "2026-11-01T00:00:00Z",
    "index_keys": [
      { "key_id": "astra-reg-2026a", "public_key": "<base64 32 bytes>",
        "not_before": "2026-07-01T00:00:00Z", "not_after": "2026-10-01T00:00:00Z",
        "comment": "quarterly" }
    ],
    "reusable_workflow_shas": ["<40-hex commit>"]
  },
  "signatures": [ … ] }
```

Правила верификации:

* `serial` **НЕ ДОЛЖЕН** быть 0 — 0 это сентинель «ещё ничего не принято»
  на стороне верификатора, так что опубликованный документ не может его
  заявлять.
* `schema` **ОБЯЗАНА** равняться `astra.registry.trust/1`. Проверяйте это
  до подписи чисто для того, чтобы неверно оформленный документ говорил
  «неверная схема», а не «ни один корень это не подписал»; это не может
  изменить итог, потому что домен дайджеста — это собственная константа
  верификатора.
* Неизвестные члены **сохраняются и игнорируются**. Более новый реестр,
  добавляющий поле, не должен ломать более старый демон, и сырой
  верифицированный `signed` переживает круговой проход, так что ничто не
  отбрасывается молча и не подписывается заново.
* Запись `index_keys` с неразбираемым ключом или неразбираемым окном
  **пропускается с предупреждением**, а не роняет всё: одна плохая строка
  не должна стоить каталога, который мог бы верифицировать другой ключ.
  Неразбираемый `not_before` трактуется как *ещё не действителен*, а
  неразбираемый `not_after` как *истёк* — отказ по умолчанию на уровне
  строки, открыто на уровне документа.
* `reusable_workflow_shas` — это список разрешённых разрешённых commit
  SHA переиспользуемого workflow, который применяет **бот реестра** (§7).
  Демон его несёт и не использует. Изменение этого — церемония корневого
  ключа, и в этом весь смысл того, что это лежит здесь.

**Ротация.** Ежеквартально, и немедленно при подозрении. Плановая ротация
публикует `trust.json`, в котором у уходящего и приходящего ключей
**перекрывающиеся окна на 30 дней**, так что `index_keys_valid_at(now)`,
возвращающая два ключа, — это нормальное состояние во время перехода, а
не аномалия.

### 4.3 Какие часы судят окно ключа

Существуют два показания часов: этой машины, и HTTP `Date` запроса,
произведшего документ.

* **Свежесть** (§5) оценивается по `now = server_date ?? local` —
  доверять показанию реестра на время одного запроса. Это ничего не
  стоит атакующему, чего у него уже не было (он мог бы отдать устаревший
  документ машине, чьи часы он не контролирует), и спасает намного более
  частый случай: ноутбук с неверными часами, которому сообщают, что его
  каталог истёк.
* **Окна валидности ключей** оцениваются по `window_now = max(local, server)`
  — сеть может подтянуть «сейчас» *вперёд* и **никогда** не толкнуть его
  *назад*. `not_after` — единственный механизм, выводящий из обращения
  скомпрометированный ключ индекса; оценка его по мгновению, поставленному
  сетью, позволила бы вору также выбрать день, навсегда, отвечая старым
  `Date`. Взятие более позднего показания делает украденный отозванный
  ключ *более* просроченным, каким бы показанием ни управлял атакующий.
* Расхождение свыше **2 часов** (`CLOCK_SKEW_TOLERANCE_HOURS`) само по
  себе является сигналом: вердикт становится `CLOCK_SKEW`, а не
  утверждением о документе. Достаточно мало, чтобы мёртвая батарейка CMOS
  сразу это спровоцировала, достаточно велико, чтобы обычный дрейф без
  NTP этого не делал.
* Всё **долговечное**, записанное от часов (метки времени последнего
  запроса, нижние границы), сначала зажимается локальными часами. Один
  ответ с `Date: Fri, 01 Jan 2100 …` иначе передвинул бы представление
  демона о настоящем на 2100 год навсегда — долговечный отказ в
  обслуживании, написанный кем угодно, кто может ответить на один запрос.

## 5. `index.json`

### 5.1 Форма

`signed` — это:

| член | тип | правило |
|---|---|---|
| `schema` | конст `astra.registry.index/1` | обязателен |
| `serial` | целое ≥ 0 | обязателен, монотонен (§5.4) |
| `issued_at` | `YYYY-MM-DDTHH:MM:SSZ` | проставляется **при подписи**, отсутствует в зафиксированном дереве |
| `expires_at` | то же | `issued_at + 30 дней` |
| `plugins` | массив | одна запись на каждый заявленный плагин, отсортировано по `id` |
| `publishers` | object, GitHub login → `signed.publishers.<owner>` | optional: one record per account a listing's `publisher` names, and absent when none does |

Временны́е метки — RFC 3339 UTC, **точность до секунд, без миллисекунд,
без смещения**. Два написания одного мгновения — это два разных
подписанных документа.

Запись плагина несёт `id`, `name`, `version`, `description`, `license`,
`capabilities`, `repository_url`, `source`, `icon_url`, `downloads`,
`stars`, `updated_at`, `download_url`, `platform_downloads` и
`releases[]`. Полная JSON Schema — `astra-registry/schema/index-v1.json`;
у неё `additionalProperties: false`, и она — авторитет насчёт списка
полей.

Два правила стоит повторить, потому что верификатор зависит от них:

* **`releases[]` — авторитетная половина**, сначала новейшие по
  прецеденту semver. У каждого релиза есть `version`, `published_at`,
  `release` (`{kind: "github_release", repo, tag}` или
  `{kind: "direct", base_url}`) и `artifacts` (ключ платформы →
  `{url, filename, sha256, size}`).
* **Плоские поля — это проекция** `releases[0]`, вычисляемая тем же
  проходом генератора, так что они не могут с ним разойтись. `version`,
  `platform_downloads` и `download_url` существуют, потому что демон
  в поставке читает ровно их.

Ключи платформы: `linux-x64`, `windows-x64`, `noarch`, плюс
зарезервированные `linux-arm64`, `windows-arm64`, `macos-x64`,
`macos-arm64`. Артефакт `noarch` записывается под **каждым поддерживаемым
ключом платформы**, так что ни одному клиенту не нужно знать это слово
(`PLATFORM_KEYS_FOR_NOARCH = ["linux-x64", "windows-x64"]`).

`downloads` и `stars` всегда `0`. Этот реестр ничего не считает.

**Стейджинговые записи** — заявка, чей релиз существует на бумаге, но
ещё без дайджеста артефакта, — помечены `staging: true`, **опущены из
`platform_downloads` и `download_url`**, и неустанавливаемы по построению:
нет дайджеста — нет установки.

> **These tables are in English in every language.** The `publishers` row of the
> table above and every table below are the English page's, copied as they are:
> they document `astra-registry/schema/index-v1.json` member for member, C21 in
> `tools/check-registry-mirrors.py` holds the English page to that file, and nobody
> on this side can review a translation of them. Each table is one object, named in
> the line above it; a rule begins with *required*, *optional* or *required when*,
> which are the schema's `required` lists. A translation is welcome; English stays
> authoritative either way.

A plugin record, `signed.plugins[]`, is:

| member | type | rule |
|---|---|---|
| `id` | string, 2–64 characters of `a-z`, `0-9` and `-`, beginning and ending with a letter or digit | required: the listing's directory name in the registry; records are sorted by it |
| `name` | string, 1–64 characters | required: the card's title, in English |
| `version` | string | required: the latest listed release, `releases[0].version` |
| `description` | string, ≤ 200 characters | required: the one-line card text, in English — `plugin.json`'s `summary`, under the name the daemon already reads. It is not `plugin.json`'s own `description`, which the index does not carry |
| `i18n` | object, locale code → `signed.plugins[].i18n.<code>` | optional: the card in other languages, read out of the attested bundle's `locales/<code>.json`. The codes are `ru`, `uk`, `de`, `fr`, `es`, `pt`, `ja`, `zh` and `ko`; `en` is never one, because `name` and `description` are the English. A client that does not read this member renders English |
| `readme` | string, ≤ 16384 characters | optional: the plugin's own README, inlined so the signature covers it and opening the store asks no third party for anything. GitHub-flavoured markdown with no raw HTML and no image outside GitHub's asset hosts. The registry's own cap is 16384 UTF-8 **bytes** (`MAX_README_BYTES`), and the schema's character bound is its backstop. Absent when the plugin ships no README |
| `author` | string, ≤ 64 characters | optional: `plugin.json`'s `author.name` — whatever the author typed, not an identity the registry proves (that is `publisher`) |
| `author_url` | string, `^https://` | optional: `plugin.json`'s `author.url` |
| `license` | string, ≤ 64 characters | required: `plugin.json`'s `license`, which `tools/validate.mjs` holds to `policy/spdx-allowlist.json` |
| `capabilities` | array of unique strings | required: `releases[0].capabilities`, or `[]` when that release declares none |
| `categories` | array of unique strings | optional: `plugin.json`'s `categories`, sorted |
| `keywords` | array of unique strings | optional: `plugin.json`'s `keywords`, sorted |
| `homepage` | string, `^https://` | optional: `plugin.json`'s `homepage` |
| `repository_url` | string, `^https://github\.com/` | required: `https://github.com/` followed by `source.repo` |
| `icon_url` | string: a `data:image/…;base64,…` URI, or empty | required: the store card's picture, inlined from the icon committed beside the listing so that it is inside the signature; the empty string when there is none. Never an `https://` URL |
| `icon` | object, `signed.plugins[].icon` | optional: the same icon `icon_url` inlines, as a content-addressed file beside the catalogue (contract 6.28.0). A client that reads it fetches `path` against the URL it fetched `index.json` from, checks the size, the SHA-256 and the magic bytes, and falls back to `icon_url` on any failure. Absent for an SVG or ICO icon and for a listing with none |
| `readme_file` | object, `signed.plugins[].readme_file` | optional: the same README `readme` inlines, as a content-addressed UTF-8 file beside the catalogue (contract 6.28.0), checked the same way, with `readme` as its fallback. Absent when the listing has no README or an empty one |
| `source` | object, `signed.plugins[].source` | required: where the bytes come from |
| `downloads` | integer ≥ 0 | required: always `0` |
| `stars` | integer ≥ 0 | required: always `0` |
| `updated_at` | `YYYY-MM-DDTHH:MM:SSZ` | required: `releases[0].published_at` |
| `added_at` | `YYYY-MM-DD` | optional: the day the plugin was first listed. `schema/plugin-v1.json` requires it of every listing, and the generator copies it through |
| `staging` | boolean | optional: `true` when the latest listed release has no artifact digest yet (*Staging entries*, above); never written as `false` |
| `download_url` | string | required: the legacy platform-agnostic URL. Empty except for an installable `noarch` release, which has one artifact for every host |
| `platform_downloads` | object, platform key → `https://` URL | required: the projection of `releases[0].artifacts`. `{}` when that release is not installable — staging, or any artifact without both `sha256` and `size` |
| `releases` | array of `signed.plugins[].releases[]`, at least one | required: newest first by semver precedence. A yanked version is not listed |
| `publisher` | string | optional: the key into `signed.publishers` — the login of the reviewed publisher record that the owner half of `source.repo` resolves to, case-insensitively, as that record's own login or one it `covers`. **Absent** when no reviewed record exists, and the absence is the answer: a client that badges on this member being present badges every listing. Never the `author` string |
| `owner_id` | integer, 1 to 2^53−1 | optional: the GitHub numeric id of the repository's owner, inside the signature: the listing's identity record's `repository_owner_id`, or failing that its effective baseline's while every later publication names the same owner. Absent for a listing with neither, and after an approved change of hands with no identity record. The same kind of id as `signed.publishers.<owner>.github_id`. A client **MUST** compare this id, never a login, and **MUST NOT** update silently when an entry that carried it now carries a different, malformed or no id. An entry that never carried one keeps the repository-name pin. It can first appear at a later serial than the entry: the registry publishes a newly gained `owner_id` with the next serial, never at one already served |

The card in one other language, `signed.plugins[].i18n.<code>`, is:

| member | type | rule |
|---|---|---|
| `name` | string, 1–64 characters | required: the card's title in that language, from the locale's `listing.name` |
| `description` | string, 1–200 characters | required: the one-line card text in that language, from the locale's `listing.description`. A half the locale does not translate is filled from English, so a block always has both, and a block identical to the English card is left out |

The icon as a file, `signed.plugins[].icon`, is:

| member | type | rule |
|---|---|---|
| `path` | string, `^assets/[0-9a-f]{64}\.(png\|webp\|jpg)$` | required: relative to the URL `index.json` was fetched from, never carrying a host; its hex is `sha256` |
| `sha256` | string, 64 lowercase hex | required: the SHA-256 of the file's bytes |
| `size` | integer, 1 to 131072 | required: the file's length in bytes; a client reads no more than this |
| `media_type` | `image/png`, `image/webp` or `image/jpeg` | required: agrees with `path`'s extension and with the file's magic bytes |

The README as a file, `signed.plugins[].readme_file`, is:

| member | type | rule |
|---|---|---|
| `path` | string, `^assets/[0-9a-f]{64}\.md$` | required: relative to the URL `index.json` was fetched from, never carrying a host; its hex is `sha256` |
| `sha256` | string, 64 lowercase hex | required: the SHA-256 of the file's bytes |
| `size` | integer, 1 to 16384 | required: the file's length in bytes; the bytes are UTF-8 markdown, the same text as `readme` |

Where a plugin's bytes come from, `signed.plugins[].source`, is:

| member | type | rule |
|---|---|---|
| `kind` | const `github` | required |
| `repo` | string, `owner/name` | required: the GitHub repository the plugin is published from. `repository_url` is built from it, and `publisher` is resolved from its owner half |
| `subdirectory` | string | optional: copied through from `plugin.json`'s `source.subdirectory` |

One release, `signed.plugins[].releases[]`, is:

| member | type | rule |
|---|---|---|
| `version` | string | required: this release's semver version |
| `published_at` | `YYYY-MM-DDTHH:MM:SSZ` | required: the GitHub Release's publication time, recorded in the version file rather than read from a clock |
| `protocol` | integer, 0–65535 | optional: the plugin protocol version the bundle speaks |
| `min_astra_version` | string | optional: the lowest Astra version the plugin's manifest says it needs |
| `capabilities` | array of unique strings | optional: the daemon's capability names, verbatim, sorted |
| `permissions` | object | optional: the manifest's `[permissions]` section, copied through unchanged. The one open object in this document (`additionalProperties: true`): its ids are the app's vocabulary, so an id this schema has never heard of is carried rather than refused. `schema/version-v1.json` says what the daemon reads from it |
| `changelog_url` | string, `^https://` | optional: copied through from the version file |
| `notes_file` | object, `signed.plugins[].releases[].notes_file` | optional: what changed in this release, as a content-addressed UTF-8 markdown file beside the catalogue: the body of the GitHub Release that `release` names, recorded in the version file at ingest like `published_at`, so a later edit of that Release is not followed. Absent when the body is empty, and on a `direct` release. A client shows it to a person deciding whether to update, and shows nothing when it is absent or fails its checks |
| `staging` | boolean | optional: `true` on a release that exists on paper and has no artifact digest yet; never written as `false` |
| `staging_reason` | string | optional: written only beside `staging: true`, copied through from the version file |
| `review` | `unreviewed` or `reviewed` | optional: the review mark, copied byte for byte from the version file. Present on every release published since the registry adopted contract 3.0.0, absent from older ones. `reviewed` means an Astra moderator read that version, and nothing more. A reader treats any other value, or a non-string, as not reviewed and never refuses the document for it |
| `low_tools` | array of unique strings | optional: the tools the release declares Low in `[tools.danger]`, copied byte for byte from the version record, `[]` included. Present means the release was probed (`[]`: it declares none); absent means it was never probed, and a client honours no declared Low tool for it. Astra runs a Low tool without asking only when this member lists it and the release's `review` is `reviewed` |
| `release` | object, `signed.plugins[].releases[].release` | required: where the artifacts are served from, which is what their URLs must sit under (§5.2) |
| `artifacts` | object, platform key → `signed.plugins[].releases[].artifacts.<platform>`, at least one | required |

Where a release is served from, `signed.plugins[].releases[].release`, is:

| member | type | rule |
|---|---|---|
| `kind` | `github_release` or `direct` | required |
| `repo` | string, `owner/name` | required when `kind` is `github_release`: the repository whose release serves the artifacts |
| `tag` | string | required when `kind` is `github_release`: that release's tag |
| `commit` | string, 40 lowercase hex digits | optional: the source commit that built the artifacts, recorded at ingest. The bot refuses a Release whose commit disagrees with its build attestation's |
| `base_url` | string, `^https://` | required when `kind` is `direct`: the prefix every artifact URL of this release sits under. Policy keeps `direct` out of the public catalogue (§5.2) |

One artifact, `signed.plugins[].releases[].artifacts.<platform>`, is:

| member | type | rule |
|---|---|---|
| `url` | string, `https://`, ≤ 1024 characters | required: where the file is downloaded from. It must sit under the prefix its release implies and end in `filename` (§5.2) |
| `filename` | string, ending `.astraplugin` | required |
| `sha256` | string, 64 lowercase hex digits | optional: the SHA-256 of the whole `.astraplugin` file (§5.2). Absent only on a staging release, which is uninstallable by construction |
| `size` | integer, 1 byte to 256 MiB | optional: that file's length in bytes (§5.2) |

Заметки к одной версии в виде файла, `signed.plugins[].releases[].notes_file`:

| member | type | rule |
|---|---|---|
| `path` | string, `^assets/[0-9a-f]{64}\.md$` | required: relative to the URL `index.json` was fetched from, never carrying a host; its hex is `sha256` |
| `sha256` | string, 64 lowercase hex | required: the SHA-256 of the file's bytes |
| `size` | integer, 1 to 8192 | required: the file's length in bytes; a client reads no more than this. The bytes are UTF-8 GitHub-flavoured markdown. Before the cut the registry turns CRLF and CR into LF, removes every C0 control except LF and TAB as well as DEL and the C1 controls U+0080–U+009F, and replaces lone surrogates and Unicode noncharacters with U+FFFD (contract 6.47.1); a Release body longer than 8192 bytes is cut at the last line break inside the limit — or, when the first 8192 bytes hold no line break, at the last UTF-8 character boundary inside them — and trimmed again. A client shows it as plain text only: no markdown or HTML rendering, no clickable links, no images, and only from a file that passed these checks (contract 6.47.0, CLIENT-107) |

A publisher record, `signed.publishers.<owner>`, is what the registry knows about the account behind a listing, keyed by that account's GitHub login. It is inside `signed`, so the signature a client already checks covers it — a badge is a claim the registry makes, and a claim outside the signature is one whoever serves the bytes could invent:

| member | type | rule |
|---|---|---|
| `display_name` | string, 1–64 characters | required: what a person sees beside the badge |
| `description` | string, 1–120 characters | optional: one line saying who this publisher is to Astra. A client renders nothing when it is absent rather than inventing a default |
| `tier` | `astra_team` or `verified` | required: a client **MUST** render on explicit membership — equal to `astra_team` or equal to `verified` — and never on the value merely being present or non-empty. An unrecognised tier is not a badge |
| `verified_at` | `YYYY-MM-DD` | required: when the evidence behind the tier was first accepted |
| `last_confirmed_at` | `YYYY-MM-DD` | optional: when that evidence last held |
| `github_id` | integer, 1 to 2^53−1 | optional: the GitHub numeric id of the account this record is for, inside the signature. The generator writes it on every record; it is optional only so an older catalogue still validates. A login can be given away and registered by anybody, and this id is never reissued, so a client that needs to know the account compares this, never the login. `astra_team` is granted only when it is one of Astra's own accounts |

### 5.2 Дайджест артефакта, и куда могут указывать URL

`artifacts.<key>.sha256` — это `sha256` всего файла `.astraplugin` — то
же число, что и предмет аттестации, и то, что хеширует демон
([`bundle-v2.md` §3.1](bundle-v2.md#31-дайджест-артефакта)). `size` — это
длина этого файла; схема ограничивает её 256 МиБ.

Каждый URL артефакта **ОБЯЗАН** быть `https://` и **ОБЯЗАН** лежать под
префиксом, который подразумевает его собственный объект `release`:

* `github_release` → `https://github.com/<repo>/releases/download/<tag>/`,
* `direct` → `base_url` релиза,

и **ОБЯЗАН** заканчиваться объявленным `filename`. Это применяется в
`astra-registry/tools/validate.mjs`, не паттерном схемы, потому что
паттерн, способный описать только GitHub, делал бы самостоятельно
размещённый случай невыразимым. `direct` существует для самостоятельно
размещённых и стейджинговых каталогов; политика держит его вне публичного
каталога.

### 5.3 Детерминизм — свойство, на которое опирается аудитор

Член `signed` `index.json` генерируется из `plugins/**` через
`tools/build-index.mjs` и **не читает часы**: те же источники + тот же
serial → те же байты. Ключи отсортированы по единице кода UTF-16, плагины
по id, релизы по semver. `--check` падает, если зафиксированный файл
отличается хоть на байт, и CI это запускает.

`issued_at`/`expires_at` добавляются `bot/sign-index.mjs` во время
подписи, а не генератором, по двум причинам: они — свойства *публикации*,
а генератор, читающий часы, невозможно было бы воспроизвести. Именно это
делает аудит из §8 вообще возможным — третья сторона может пересобрать
содержимое каталога из дерева git и сравнить его с тем, что было
подписано.

### 5.4 Serial

* **Монотонный**, выведен из `git rev-list --count HEAD -- plugins` на
  дефолтной ветке. Никогда не прочитан-и-инкрементирован из файла: два
  слияния в ту же минуту оба читают *N* и оба пишут *N+1*, и второй молча
  отменяет увеличение первого. Число коммитов — свойство истории, так что
  параллельные слияния получают разные значения по построению.
  Ограничение по пути означает, что коммит в документацию не сдвигает
  номер версии каталога.
* Верификатор держит **нижнюю границу serial** на каталог URL и
  отклоняет всё ниже неё. Граница — `max(в памяти, на диске)` и живёт в
  состоянии, которым владеет демон, с MAC (`astra.registry.state/1`), **не**
  в кэше индекса: кэш — это удобство, которое можно удалить в любой
  момент, а граница — решение безопасности, которое обязано пережить
  именно то удаление, которое совершил бы атакующий. Она монотонна *в
  коде*, так что порча файла состояния сбрасывает файл, а не работающий
  процесс.

Три документа, три правила serial, и различия намеренны:

| документ | принимается когда | почему |
|---|---|---|
| `trust.json` | **строго больше**, чем удерживаемое | он меняется только при ротации ключа, так что «тот же serial, другие байты» — попытка отката и ничего больше |
| `index.json` | **не ниже** границы | обычная переопубликация |
| `revocations.json` | **больше или равно** на диске; **строго больший** serial заменяет набор, меньший-или-равный может только **добавлять** | список подписывается заново по расписанию, чтобы оставаться внутри своего 7-дневного окна; отказ от равного заблокировал бы установки в каждую тихую неделю. «Тот же serial, меньше записей» — это replay, а только-добавление это побеждает |

MAC на файле состояния — это **растяжка, не граница**: ключ живёт в том
же каталоге 0700, что и файл, который он аутентифицирует, так что
атакующий, способный читать этот каталог, может его подделать. Это
поднимает планку с «отредактировать файл» до «найти и использовать
ключ». Настоящая граница — это каталог — соседний с `plugins/`, никогда
не потомок, так что субъект этих решений не является также их автором.

### 5.5 Свежесть, и асимметрия, которая важнее всего

| документ | TTL | чего стоит устаревание |
|---|---|---|
| `index.json` | **30 дней** (`CATALOG_TTL_DAYS` / `CATALOG_MAX_AGE_DAYS`) | **баннер**. Просмотр говорит, что каталог старый. **Закешированные, закреплённые по дайджесту записи остаются устанавливаемыми.** |
| `revocations.json` | **7 дней** (`REVOCATION_TTL_DAYS` / `REVOCATION_MAX_AGE_DAYS`) | **жёсткий блок** новых установок |

Эта асимметрия — вся политика свежести, и она следует из того, для чего
предназначен каждый документ. Запись каталога — это *дайджест*, а
дайджест не истекает: атакующий, замораживающий реестр так, чтобы вы
держали запись, которую уже верифицировали, ничего не выигрывает. Список
отзыва — противоположность — «продолжать» там означает «продолжать
устанавливать то, что мы, возможно, уже отозвали» — так что этот блокирует:

> `REVOCATIONS_STALE: Astra can't check whether this plugin has been withdrawn.
> The withdrawal list it has is N days old and Astra will not install with one
> older than 7 days. Reconnect to the network and try again. Plugins already
> installed keep running.`

Обратите внимание на последнее предложение. Устаревание никогда не
останавливает уже работающий плагин.

Коды вердиктов, которые эмитирует соответствующий спецификации клиент, от
самого серьёзного (`IndexVerdict::code`):

| код | значение |
|---|---|
| `SIGNATURE_INVALID` | подписи были предложены, и ни одна не сделана доверенным ключом. **Единственный код, означающий подделку.** Часы не участвуют в приходе к нему, так что никакие часы не могут его оправдать. |
| `SIGNATURE_KEY_EXPIRED` | делегированный ключ подписал его вне своего окна, оценено с серверным `Date` в руках (так что расхождение часов — не оправдание) |
| `CLOCK_SKEW` | часы этой машины и временны́е метки документа не могут быть верны оба, а подпись верифицировалась — так что подозреваются часы |
| `CATALOG_STALE` | после `expires_at` |
| `FRESHNESS_UNKNOWN` | нет `issued_at` и нет `expires_at` — написанный вручную локальный каталог |
| `UNSIGNED` | нет подписей, или нет якоря доверия, против которого их проверять |

`SIGNATURE_INVALID` и `SIGNATURE_KEY_EXPIRED` — это **отказы**: документ
вообще не читается, и для него не предлагается закешированный откат.
`UNSIGNED` — не отказ — это состояние мира до церемонии и состояние
любого локального каталога — но он никогда не может повысить запись до
полностью доверенной.

Откуда документ был **получен, никогда не является входным параметром**.
Каталогу верят, потому что его подписал делегированный ключ;
`plugins.registry_url` — это обычная конфигурация, и от каталога
ожидается, что он будет переезжать между хостами. Путь верификации демона
не содержит проверки имени хоста и не должен её обрести.

## 6. `revocations.json`

### 6.1 Форма

```json
{ "signed": {
    "schema": "astra.registry.revocations/1",
    "serial": 12,
    "issued_at": "…", "expires_at": "…",
    "revocations": [
      { "kind": "digest", "value": "<64 hex>",
        "id": "ASTRA-2026-0001", "severity": "critical", "action": "disable",
        "reason": "Exfiltrated conversation history to an attacker-controlled host.",
        "advisory_url": "https://…" }
    ] },
  "signatures": [ … ] }
```

Сгенерировано из одного файла на рекомендацию под
`astra-registry/tools/revocations/` через `tools/build-revocations.mjs`;
одна рекомендация становится одной записью на каждый ключ, который она
называет, и каждая запись несёт id рекомендации, серьёзность, действие,
причину и URL, потому что клиент показывает ровно одну из них — первую,
что совпала, — и каждая должна стоять сама по себе. Записи отсортированы
по `(kind, value)`, так что документ детерминирован.

### 6.2 Словарь видов

`RevocationKind` в `astra-daemon/src/plugins/trust.rs` — авторитет;
таблица `KINDS` реестра существует, чтобы реестр не мог опубликовать вид,
который демон молча проигнорировал бы — неизвестный вид — это отзыв,
который не происходит.

| вид | `value` | совпадает с |
|---|---|---|
| `digest` | 64 hex в нижнем регистре | `sha256` всего `.astraplugin`, сравнивается без учёта регистра |
| `binary` | 64 hex в нижнем регистре | `sha256` **разрешённого файла `entry.command`** |
| `id` | id плагина | каждая версия этого плагина |
| `id_version` | `<id>@<semver>` | ровно тот релиз |
| `version_range` | id плагина + окно `versions` | см. §6.3 |
| `identity` | `github:owner/repo` или `origin:host` | закреплённая идентичность издателя |
| `publisher_key` | id ключа | `signer_key_id` записи доверия |

`action` — это `block_install`, `disable` или `warn`. `warn` не блокирует
установку; `disable` также останавливает и отключает уже установленную
копию. `severity` (`critical` / `high` / `moderate` / `low`) — только
рекомендательная — поведение от неё не зависит.

`reason` показывается пользователю **дословно** в уведомлении, которое
демон помечает постоянным, так что генератор отклоняет текст, содержащий
bidi-переопределения или соединители нулевой ширины, и ограничивает его
300 символами.

### 6.3 Окна версий

Форма и семантика OSV: `introduced` **включительная**, `fixed`
**исключительная**, оба опциональны, а `{}` означает каждую версию — что
делает `version_range` строгим обобщением `id`. `introduced == fixed` не
покрывает ничего и отклоняется при сборке.

Порядок — стандартный прецедент semver, так что `1.0.0-rc.1 < 1.0.0`:
рекомендация, говорящая «исправлено в 1.0.0», не должна оставлять
`1.0.0-rc.1` неотозванным. Метаданные сборки игнорируются (semver §10).
**Строка версии, которую ни одна сторона не может разобрать, находится
*внутри* окна** — альтернатива в том, что `version = "totally-fine"`
проскользнула бы мимо каждой границы, которую могла бы выразить
рекомендация, и атакующий выбирает эту строку.

### 6.4 Верификация строгая, в отличие от каталога

`verify_index_document` возвращает градуированный вердикт;
`verify_revocations_document` возвращает `Err`. Отсутствие якоря доверия,
отсутствие подписи, подпись от постороннего, или подпись от ключа вне
своего окна — все это провалы. Список отзыва запрашивается только для
того, чтобы что-то *отклонить*, так что документ, который никто не может
атрибутировать, имеет ровно одно безопасное прочтение — «это не список
отзыва» — и возврат его как пустого набора был бы предпочтительным итогом
для атакующего, достижимым отдачей вообще любого файла.

Отсутствие пригодного списка обрабатывается на уровень выше, 7-дневным
блоком (§5.5). Именно это, а не разрешительный парсер, не даёт простою
реестра стать тихой потерей применения.

Закешированный список **перепроверяется при каждой загрузке**, никогда не
доверяется потому, что этот демон однажды его написал, — именно это
позволяет закешированной копии быть входными данными уровня установки, и
именно поэтому ротация ключа выводит из обращения закешированный список в
тот же момент, что и живой.

### 6.5 Дыра сайдлоада, закрытая у источника

Рекомендация только по дайджесту по умолчанию оставляет дыру: отзовите по
дайджесту, и пользователь может удалить (сбросив запись доверия, из
которой был прочитан дайджест), скопировать `plugin.toml` и бинарник в
каталог, и сайдлоаднуть тот же код. У каталога нет архива, так что у него
нет дайджеста бандла и нет подписанта.

Генератор поэтому **отклоняет рекомендацию, у которой каждая запись
закреплена на чём-то, чего у каталога быть не может.** Хотя бы одна
запись **ОБЯЗАНА** быть вида `binary`, `id`, `id_version` или
`version_range`. `identity` и `publisher_key` явно не считаются.

Пять точек применения потребляют список: установка (§5.3-A.4 плана),
разрешение обновления, путь импорта, путь сайдлоада, и периодическое
пересечение списка с установленными плагинами по записанному
`artifact_sha256`.

## 7. Происхождение — что проверяет реестр, чего демон не может

### 7.1 При приёме (бот реестра, `bot/lib/attestation.mjs`)

1. `gh attestation verify <file> --repo <repo> --signer-workflow <path>
   --format json`. Это доказывает, что workflow в этом репозитории собрал
   эти байты и что Sigstore это записал.
2. **Дайджест предмета аттестации ОБЯЗАН равняться `sha256` артефакта** —
   третье из трёх мест этого числа (`E_ATTESTATION_SUBJECT_MISMATCH`).
3. Исходный репозиторий сертификата ОБЯЗАН быть
   `https://github.com/<repo>` (`E_ATTESTATION_REPO_MISMATCH`).
4. **Разрешённый commit SHA переиспользуемого workflow** считывается
   обратно из сертификата и ОБЯЗАН появляться в `reusable_workflow_shas`
   `trust.json` (`E_WORKFLOW_NOT_ALLOWED`). Отсутствующий SHA — это
   провал, не значение по умолчанию (`E_ATTESTATION_INVALID`).

Шаг 4 — это то, что делает изменяемый тег `@v1` непригодным как цепочку
поставки: тег можно перенацелить на любой коммит, а аттестация всё равно
будет называть правильный репозиторий и файл workflow. Изменение этого
списка разрешённого — церемония корневого ключа.

Этот список разрешённого теперь существует: с тех пор как тег переехал
2026-08-19, подписанный `trust.json` называет два коммита — тот, на который
указывает `plugin-release/v1`, и тот, на который он указывал раньше, — а
эта страница не называет ни одного: SHA, скопированный в спецификацию, это
копия удалённого репозитория, которую никто не сверяет. Так что
`E_TRUST_UNPROVISIONED` больше не останавливает приём, и шаг 4 в силе —
сборка, произведённая любым другим workflow, отклоняется с
`E_WORKFLOW_NOT_ALLOWED`. Половина на стороне демона по-прежнему
отказывает по умолчанию по другой причине: сам каталог не несёт подписи
(§0.1).

### 7.2 Не реализовано: контрподпись за релиз

`PRODUCTION_PLAN` §5.2 специфицирует контрподпись за релиз над

```
SHA256("astra-registry-countersign-v1" ‖ 0x00 ‖ id ‖ 0x00 ‖ version ‖ 0x00 ‖ platform ‖ 0x00 ‖ artifact_sha256)
```

**Ничто сегодня это не вычисляет и не проверяет.** Эта строка появляется
в плане и нигде ни в одном из трёх репозиториев. Подлинность записи
сегодня приходит из подписи конверта индекса, покрывающей весь каталог.
Не реализуйте верификатор против этого раздела, ожидая найти такое поле.

### 7.3 Что делает демон вместо этого

Демон не выполняет **никакой** верификации Sigstore: аттестации
проверяются в CI бота, где существуют сеть, API GitHub и `gh`. Локально
он делает две вещи, и их сочетание — это то, что ограничивает
компрометацию ключа реестра «публикацией новых плагинов»:

* **TOFU-закрепление.** При первой установке он записывает идентичность,
  которую заявила заявка (`{kind: "github", repo}` или
  `{kind: "origin", host}`). Обновление, чья идентичность отличается, —
  **жёсткий блок без обхода, никогда**.
* **Привязка URL-к-идентичности.** URL артефакта обязан лежать под
  пространством релизов закреплённого репозитория, сравниваемым по хосту
  и префиксу пути после разрешения редиректа. Идентичность — это
  репозиторий, который **заявляет** запись, никогда репозиторий,
  подразумеваемый URL, — выведение его из URL сделало бы проверку
  тавтологичной при первой установке.

Остаточный риск, названный, потому что интерфейс не должен преувеличивать:
`identity` — это строка, которую утверждает реестр. Скомпрометированный
ключ индекса может опубликовать запись с правдивой идентичностью и
сфабрикованным блоком происхождения. Проверка URL заставляет байты
приходить из пространства релизов закреплённого репозитория; компрометация
репозитория плюс реестра побеждает обе.

## 8. Процедура аудита

Всё в опубликованном каталоге проверяемо третьей стороной без доступа к
какому-либо приватному ключу. Это процедура. Шаги, помеченные
**инструмент**, имеют скрипт в `astra-registry`; шаги, помеченные
**вручную**, пока нет, и `registry/tools/audit-index.sh`, названный в
`PRODUCTION_PLAN` §5.5, **сегодня не существует** — он описан здесь как
процедура, которую он автоматизирует.

**A. Воспроизвести содержимое каталога.** *(инструмент)*

```sh
git clone <registry repo> && cd astra-registry
node tools/build-index.mjs --check          # byte-identical regeneration
node tools/build-revocations.mjs --check
node tools/validate.mjs                     # schema + URL pinning + digests
```

Затем сравните опубликованный член `signed` с регенерированным,
игнорируя только `issued_at` и `expires_at` (§5.3). Любое другое отличие
— это каталог, не совпадающий с собственной историей git.

*Что это печатает сегодня* (проверено при написании этого документа): оба
запуска `--check` сообщают «побайтово идентично свежей генерации» на
serial 1 с 0 подписями, а `validate.mjs` **проваливается** — все
одиннадцать заявок являются стейджинговыми записями без дайджеста
артефакта, что она отклоняет, если не передан `--allow-staging`. Это
правильный ответ для каталога, чьи плагины ещё не выпущены, и это
причина, по которой ничто в нём не устанавливаемо.

**B. Проверить цепочку подписи.** *(инструмент)*

```sh
node bot/sign-index.mjs --verify registry/v1/index.json --trust registry/v1/trust.json
```

и, вручную, что `trust.json` верифицируется под ключом из
`registry/v1/root.json`, чей отпечаток совпадает с тем, что логирует ваш
бинарник Astra. Пересчитайте независимо, если предпочитаете:
`SHA-256(domain ‖ 0x00 ‖ JCS(signed))`, Ed25519-верифицируйте, согласно
§2–§3.

*Что это печатает сегодня:* `FAIL … no trusted key was supplied (offered:
none; trusted: none)` — нет `trust.json`, который можно передать, и нет
корня, которым можно его верифицировать (§0.1). Верификатор, сообщающий
что-либо другое против текущего дерева, лгал бы.

**C. Проверить serial и окно.** *(вручную)* `serial` обязан быть ≥
последнего, что вы видели; `expires_at − issued_at` обязана быть 30 дней
для каталога и 7 для списка отзыва; `key_id` обязан быть ключом,
названным `trust.json`, с окном, содержащим `issued_at`.

**D. Проверить каждый артефакт против публичного журнала прозрачности.**
*(вручную)* Для каждого релиза в индексе — `<…>` являются
заполнителями, читаемыми из записи индекса, так что эти две команды —
шаблон, а не копипаста:

```sh
curl -fL -o a.astraplugin "<artifacts.<key>.url>"
sha256sum a.astraplugin                     # must equal artifacts.<key>.sha256
gh attestation verify a.astraplugin \
   --repo <release.repo> \
   --signer-workflow <AstraPlugins>/.github/workflows/plugin-release.yml \
   --format json
```

`--repo` — это репозиторий **автора**, из `release.repo` записи индекса.
`--signer-workflow` — это **общий переиспользуемый** workflow, который
собрал его — тот, к которому `astra-plugin init-ci` закрепляет
вызывающего, удерживаемый ботом как `DEFAULT_SIGNER_WORKFLOW` в
`astra-registry/bot/ingest.mjs` и сверяемый с файлом, существующим в
`AstraPlugins/.github/workflows/`. Возьмите точную строку из этой
константы, а не восстанавливайте её сами; переставленный путь не
совпадёт ни с одной аттестацией вообще, и каждый честный артефакт тогда
будет выглядеть так, будто её у него нет.

`gh attestation verify` забирает пакет Sigstore для этого дайджеста
артефакта и сверяет его против корня доверия Sigstore, **включая
доказательство включения в журнал прозрачности Rekor**. Из его JSON-вывода
вручную утвердите то, что бот утверждает при приёме (§7.1): дайджест
предмета равен дайджесту файла, исходный репозиторий — это репозиторий,
который называет индекс, и разрешённый commit SHA workflow-подписанта
входит в `reusable_workflow_shas` `trust.json`.

Запись, которую реестр опубликовал для артефакта **без** аттестации, или
чья аттестация называет другой репозиторий, — это ровно то обнаружение
постфактум, для которого существует эта процедура: ничто не мешает
скомпрометированному ключу реестра опубликовать *новый* плагин, и
возможность аудита — это вся суть смягчения.

**E. Проверить сам бандл.** *(инструмент)* Запустите
[`bundle-v2.md` §13](bundle-v2.md#13-алгоритм-верификации) над
скачанным файлом, и подтвердите, что его `MANIFEST.json` — `plugin_id`,
`version`, `platform` и `permissions_hash` — совпадают с записью индекса.

## 9. Сводка того, что в силе сегодня

| свойство | статус |
|---|---|
| форматы документов, конверт, конструкция подписи, профиль JCS | реализовано на обоих концах, перекрёстно протестировано фикстурой |
| корневые ключи | **выданы** 2026-08-11 — те же два с обеих сторон |
| `trust.json` | **подписан** под `astra-root-2026a`, делегирует `astra-index-2026a` и допускает один commit workflow |
| подписи `index.json` / `revocations.json` | пустые массивы в зафиксированном дереве, намеренно, и ни один клиент их не читает; копии, которые получают клиенты (`signed`, Pages), **подписаны** `astra-index-2026a`: каталог — с 2026-09-20, список отзыва на Pages — с коммита astra-registry `654b942` (2026-10-05) |
| вердикты каталога, нижние границы serial, свежесть, обработка часов | реализовано в демоне и покрыто тестами |
| словарь отзыва, сопоставление, пять точек применения | реализовано и **в силе**: обычная сборка применяет отзыв с первого получения списка, валидного по подписи, а Pages отдаёт такой список с `654b942` |
| проверка аттестации сборки при приёме | реализовано и в силе; список разрешённого workflow приходит из подписанного `trust.json` |
| контрподпись за релиз | специфицирована только в плане; **реализации нет** |
| `audit-index.sh` | не существует; §8 — ручная процедура |

---

*Источники, проверенные при написании этого документа:
`astra-registry/schema/{index-v1,version-v1,plugin-v1}.json`;
`astra-registry/tools/lib/canonical.mjs`; `astra-registry/tools/lib/revocations.mjs`;
`astra-registry/tools/build-index.mjs`; `astra-registry/bot/lib/sign.mjs`;
`astra-registry/bot/sign-index.mjs`; `astra-registry/bot/lib/attestation.mjs`;
`astra-registry/registry/v1/{root,index,revocations}.json`;
`astra-registry/SECURITY.md`;
`Astra/astra-rs/astra-daemon/src/plugins/trust.rs`;
`Astra/astra-rs/astra-daemon/src/plugins/registry_client.rs`;
`Astra/astra-rs/astra-daemon/src/plugins/manager.rs` (`refresh_revocations`).*
