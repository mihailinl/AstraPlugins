> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/spec/registry-index.md) es la referencia autorizada.

# Los documentos firmados del registro — especificación normativa

**Estado:** normativo para los formatos de documento y las reglas de
verificación. **En vigor:** la cadena de firmas descrita aquí está
especificada, implementada en ambos extremos, y anclada de extremo a extremo —
consulta el §0.1
antes de confiar en ninguna frase de este
archivo como garantía de seguridad.

Cuatro documentos, tres schemas, una construcción de firma:

| documento | string de schema | firmado por | copia de este repo |
|---|---|---|---|
| `root.json` | `astra.registry.root/1` | **nada** — es una transcripción de claves compiladas en Astra | `astra-registry/registry/v1/root.json` |
| `trust.json` | `astra.registry.trust/1` | una clave **raíz** | publicado junto al catálogo |
| `index.json` | `astra.registry.index/1` | una clave de **índice** en la que delega `trust.json` | `astra-registry/registry/v1/index.json` |
| `revocations.json` | `astra.registry.revocations/1` | la misma clave de índice | `astra-registry/registry/v1/revocations.json` |

Las palabras de requisito siguen RFC 2119.

---

## 0. Qué responde esta cadena, y qué no

Responde: *¿es este el catálogo que publicó el registro de Astra, está
actualizado, y se ha retirado algo de él?* Es lo único que hace seguro
instalar desde un registro en caché, porque el registro fija un digest
de artefacto y un digest no caduca.

**No** responde *quién compiló el plugin*. Eso es la attestation de
compilación de GitHub, comprobada por el bot del registro en la
ingesta (§7), nunca por el daemon. Lo que tiene el daemon es una
*afirmación* del registro sobre el autor, fijada en la primera
instalación (TOFU) y vinculada a la URL de descarga — consulta el
§7.3. El texto de la UI está obligado a decir "mismo autor que antes"
y nunca "compilación verificada".

### 0.1 Dónde está la cadena — lee esto primero

* `astra-registry/registry/v1/root.json` lleva
  `"status": "provisioned"` y dos claves Ed25519. La ceremonia en
  `astra-registry/SECURITY.md` §4 (`tools/keygen-root.sh`) se ejecutó
  sin conexión el 2026-08-11.
* `PRODUCTION_ROOT_KEYS` de `astra-daemon` lista las mismas dos. La
  copia del registro es pública para que un tercero pueda leerlas sin
  desensamblar un binario, y para que un desacuerdo entre ambas sea
  visible; las mitades privadas nunca estuvieron en una máquina
  conectada a red.
* **Una clave raíz no firma un catálogo.** Firma `trust.json`, que
  delega en una clave de firma de índice. **Ese documento ya está
  firmado.** `registry/v1/trust.json` se verifica bajo
  `astra-root-2026a`, delega en la clave de firma de índice
  `astra-index-2026a`, y nombra los commits del workflow
  reutilizable que el bot aceptará en una attestation de compilación — dos
  de ellos desde que la etiqueta se movió el 2026-08-19: al que apunta
  `plugin-release/v1`, y al que apuntaba antes. El propio
  `node tools/sign-trust.mjs --verify registry/v1/trust.json` del
  registro imprime los tres hechos. Así que `E_TRUST_UNPROVISIONED`
  ya no se dispara en la ingesta.
* **El catálogo que reciben los clientes está firmado con ella.** Desde el
  2026-09-20 el firmante del registro (`astra-registry/.github/workflows/sign.yml`)
  es el único publicador de lo que leen los clientes. Firma `index.json` y
  `revocations.json` con `astra-index-2026a`, los confirma en la rama
  `signed` y despliega los documentos de esa rama en Pages. Comprobado el
  2026-09-24: el `index.json` que sirve Pages se verifica bajo
  `astra-index-2026a` contra el `trust.json` servido a su lado, con número
  de serie 52. El `classify_signature` del daemon separa las dos formas en
  que un catálogo aún puede llegar sin firmar: `NoTrustAnchor` significa que
  ningún `trust.json` verificado llegó a la compilación, así que no hay
  clave con la que comprobar ninguna firma; `NoSignatures` significa que el
  ancla está y el catálogo mismo no lleva ninguna.
* Las copias confirmadas en `main` del registro — `registry/v1/index.json` y
  `registry/v1/revocations.json` — llevan `"signatures": []` a propósito:
  "sin firmar" dicho en voz alta, donde un miembro ausente no podría
  distinguirse de uno eliminado. Ningún cliente las lee; las copias firmadas
  están en `signed` y en Pages.
* **La lista de retirada que sirve Pages también está firmada**, desde el
  commit de astra-registry `654b942` (2026-10-05), que añadió
  `policy/pages-withdrawal-list.json`. Porque `verify_revocations_document`
  es estricto (§6.4), un daemon sigue en `RevocationFreshness::NotEnforced`
  solo hasta que obtiene una vez una lista con firma válida. A partir de
  entonces aplica las retiradas, le afecta el bloqueo de 7 días de §5.5, y no
  vuelve a desarmarse.

Todo lo de abajo describe el formato y el algoritmo, y nada de eso
cambió cuando llegó el último enlace. La ceremonia de la raíz ya
se ha ejecutado, la delegación está firmada, y el `index.json` que
reciben los clientes lleva una firma en su array `signatures`, así que la
mitad de la cadena que corresponde al catálogo tiene peso en la máquina de
un usuario, y también la mitad de la lista de retirada: Pages sirve la
lista firmada.

## 1. El sobre

Cada documento firmado tiene la misma forma exterior:

```json
{
  "$comment": "…free text…",
  "signed":     { "schema": "…", "serial": 1, "…": "…" },
  "signatures": [ { "key_id": "astra-reg-2026a", "sig": "<base64, 88 chars>" } ]
}
```

* **Solo `signed` está autenticado.** Nada fuera de él puede leerse
  como un hecho — ni `$comment`, ni los strings de `key_id`, ni la
  propia forma de la lista de firmas.
* `sig` es base64 de la **firma Ed25519 cruda de 64 bytes**. El schema
  del índice fija la ortografía: `^[A-Za-z0-9+/]{86}==$`.
* `key_id` es una **pista** para logging y selección de clave. Un
  verificador **DEBE** probar cada clave de confianza contra cada
  firma ofrecida y **DEBE** reportar la `key_id` de la clave que
  realmente verificó, nunca la que afirmaba el documento. Un documento
  que mienta sobre quién lo firmó igual verifica si lo hizo una clave
  de confianza, y nunca verifica solo porque nombró la clave correcta.
* Un array `signatures` vacío significa sin firmar. No es una forma de
  error; es el estado previo a la ceremonia y el estado de cualquier
  catálogo local escrito a mano.

## 2. La entrada de firma

```
digest = SHA-256( domain ‖ 0x00 ‖ JCS(signed) )
sig    = Ed25519(private_key, digest)
```

* `domain` es el string de schema del documento: `astra.registry.trust/1`,
  `astra.registry.index/1`, o `astra.registry.revocations/1`.
* **El verificador suministra `domain` desde su propia constante,
  nunca desde el miembro `schema` del archivo que está leyendo.** De
  lo contrario, una firma sobre un `trust.json` sería reproducible
  como firma sobre un `index.json` editando un string — y cualquiera
  que consiguiera firmar un catálogo podría entonces publicar una
  lista de retirada *vacía* y apagar el mecanismo.
* El `0x00` es lo que impide que un dominio que es prefijo de otro
  colisione con él.
* La verificación Ed25519 **DEBERÍA** ser estricta
  (`ed25519_dalek::verify_strict`, o equivalente): rechazar claves
  públicas de orden bajo y las codificaciones maleables que un
  verificador permisivo acepta.
* La firma es sobre el digest SHA-256, pasado a Ed25519 como un mensaje
  ordinario. No actives ningún modo "pre-hasheado"; Ed25519 hashea
  internamente y esta construcción le da 32 bytes.

Ambos extremos de esto existen y concuerdan por prueba:
`astra-registry/bot/lib/sign.mjs` (`signingDigest`, `signEnvelope`,
`verifyEnvelope`) y `astra-daemon/src/plugins/trust.rs`
(`signing_digest`, `verify_envelope`). `astra-registry/bot/fixtures/index/`
contiene un documento producido por el firmante de JavaScript que el
verificador de Rust comprueba byte a byte, así que ninguno de los dos
puede desviarse sin un build en rojo.

## 3. Canonicalización (perfil JCS)

`JCS(signed)` es JSON canónico según RFC 8785, con un estrechamiento
deliberado.

* **Las claves de objeto se ordenan por unidad de código UTF-16** (RFC
  8785 §3.2.3). Eso es lo que hace por defecto
  `Array.prototype.sort()` de JavaScript, y el lado de Rust lo
  deletrea explícitamente
  (`a.encode_utf16().cmp(b.encode_utf16())`) en lugar de asumir orden
  de bytes. Para claves todo-ASCII los dos órdenes coinciden; por
  encima del BMP no.
* **Sin espacios en blanco insignificantes.** Forma compacta.
* Los **strings** se escapan como exige RFC 8785 §3.2.2.2: escapar
  `"`, `\` y los controles C0 (formas cortas donde existan), dejar `/`
  y todo lo no-ASCII como UTF-8 literal.
* **Los números DEBEN ser enteros en ±(2^53 − 1)** —
  `Number.MAX_SAFE_INTEGER` de JavaScript. Ambas implementaciones
  **rechazan** cualquier otra cosa en lugar de implementar la
  canonicalización de punto flotante del §3.2.2. El registro solo
  emite enteros (`serial`, `size`, `protocol`), y una implementación
  que acierte el §3.2.2 *casi* del todo produce firmas que verifican
  en un lado y no en el otro. `1.0` y `1` son el mismo número JSON y
  ambos serializan como `1`.
* **Las claves de objeto duplicadas DEBEN rechazarse en el momento del
  análisis**, no resolverse (RFC 8785 §3.1). `{"a":1,"a":2}` significa
  dos cosas, y un documento firmado debe significar una. Los bytes
  después del documento se rechazan por la misma razón.
* Los miembros cuyo valor sea `undefined` no existen; eso no existe en
  JSON. (El serializador del registro los descarta; un parser JSON
  nunca produce uno.)

El archivo bonito confirmado en el repositorio lo produce el *mismo*
serializador (`stableStringify`) con el mismo orden de claves, así que
un revisor que lee un diff está leyendo los bytes que se firman,
salvo espacios en blanco.

## 4. Claves, delegación y rotación

### 4.1 Raíces

* Ed25519. Las mitades públicas están **compiladas en Astra**, base64
  de los 32 bytes crudos.
* **Dos ranuras**, generadas en una ceremonia sin conexión: una
  `Active`, una `Reserve` que nunca se usa hasta que hay que
  reemplazar una raíz. Ambas se distribuyen desde el primer día, así
  que reemplazar una raíz es una firma en lugar de un día de corte.
* Una raíz firma **`trust.json` y nada más**. Una firma raíz nunca
  aparece en `index.json`, en `revocations.json`, ni en un paquete.
* `root.json` es una transcripción, no una autoridad: está sin firmar
  a propósito — un documento raíz autofirmado no demuestra nada que
  la clave compilada no demuestre ya. Existe para que las dos copias
  puedan compararse. El `fingerprint_sha256` de cada entrada es
  SHA-256 sobre la clave pública cruda de 32 bytes, hex en
  minúsculas; el mismo valor que imprime `tools/keygen-root.sh` y que
  registra el daemon cuando una firma raíz verifica.
* Existen raíces de prueba (`astra-registry/tools/testkeys/`, mitades
  privadas confirmadas a propósito, `key_id` con prefijo
  `TEST-ONLY-DO-NOT-TRUST-`). El daemon solo puede compilarlas detrás
  del feature no predeterminado `insecure-test-trust-roots` **en un
  perfil de depuración**; pedirlo en un perfil de release es un
  `compile_error!`.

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

Reglas de verificación:

* `serial` **NO DEBE** ser 0 — 0 es el centinela "todavía nada
  aceptado" del lado del verificador, así que un documento publicado
  no puede reclamarlo.
* `schema` **DEBE** ser igual a `astra.registry.trust/1`. Compruébalo
  antes de la firma únicamente para que un documento mal archivado
  diga "schema incorrecto" en lugar de "ninguna raíz firmó esto"; no
  puede cambiar el resultado, porque el dominio del digest es la
  propia constante del verificador.
* Los miembros desconocidos se **conservan e ignoran**. Un registro
  más nuevo que añada un campo no debe inutilizar a un daemon más
  antiguo, y el `signed` verificado en crudo sobrevive un round trip,
  así que nada se descarta y refirma en silencio.
* Una entrada de `index_keys` con una clave no analizable o una
  ventana no analizable se **omite con un aviso**, no es fatal: una
  fila mala no debe costarle un catálogo que otra clave podría
  verificar. Un `not_before` no analizable se trata como *todavía no
  válido* y un `not_after` no analizable como *caducado* — fail
  closed en la fila, abierto en el documento.
* `reusable_workflow_shas` es la lista blanca de SHA de commit de
  workflow reutilizable resueltos que aplica el **bot del registro**
  (§7). El daemon la lleva y no la usa. Cambiarla es una ceremonia de
  clave raíz, que es todo el sentido de ponerla aquí.

**Rotación.** Trimestral, e inmediata ante sospecha. Una rotación
planificada publica un `trust.json` en el que la clave saliente y la
entrante tienen **ventanas solapadas durante 30 días**, así que
`index_keys_valid_at(now)` devolviendo dos claves es el estado normal
durante un cambio, no una anomalía.

### 4.3 Qué reloj juzga una ventana de clave

Existen dos lecturas de reloj: la de esta máquina, y el `Date` HTTP
del fetch que produjo el documento.

* La **actualidad** (§5) se juzga en `now = server_date ?? local` —
  cree la lectura del registro durante la duración de un fetch. Esto
  no le cuesta al atacante nada que no tuviera ya (podría servir un
  documento obsoleto a una máquina cuyo reloj no controla) y rescata
  el caso mucho más común: un portátil con el reloj mal a quien se le
  dice que su catálogo ha caducado.
* Las **ventanas de validez de clave** se juzgan en
  `window_now = max(local, server)` — la red puede tirar de "now"
  *hacia adelante* y **nunca** empujarlo hacia *atrás*. `not_after`
  es el único mecanismo que retira una clave de índice comprometida;
  juzgarlo en un instante suministrado por la red le permitiría al
  ladrón también elegir el día, para siempre, respondiendo con un
  `Date` antiguo. Tomar la lectura más tardía hace que una clave
  retirada robada quede *más* caducada, controle el atacante la
  lectura que controle.
* Un desacuerdo más allá de **2 horas** (`CLOCK_SKEW_TOLERANCE_HOURS`)
  es en sí mismo la señal: el veredicto se convierte en `CLOCK_SKEW`
  en lugar de una afirmación sobre el documento. Lo bastante pequeño
  para que una batería CMOS muerta lo dispare de inmediato, lo
  bastante grande para que el desfase ordinario sin NTP no lo haga.
* Cualquier cosa **duradera** escrita a partir de un reloj (marcas de
  tiempo de la última obtención, pisos) se fija primero al reloj
  local. Una respuesta con `Date: Fri, 01 Jan 2100 …` de otro modo
  movería permanentemente la noción de presente de un daemon a 2100 —
  una denegación de servicio duradera escrita por cualquiera que
  pueda responder a un solo fetch.

## 5. `index.json`

### 5.1 Forma

`signed` es:

| miembro | tipo | regla |
|---|---|---|
| `schema` | const `astra.registry.index/1` | obligatorio |
| `serial` | integer ≥ 0 | obligatorio, monótono (§5.4) |
| `issued_at` | `YYYY-MM-DDTHH:MM:SSZ` | sellado **al firmar**, ausente en el árbol confirmado |
| `expires_at` | igual | `issued_at + 30 días` |
| `plugins` | array | un registro por plugin listado, ordenado por `id` |
| `publishers` | object, GitHub login → `signed.publishers.<owner>` | optional: one record per account a listing's `publisher` names, and absent when none does |

Las marcas de tiempo son RFC 3339 UTC, **precisión de segundos, sin
milisegundos, sin offset**. Dos ortografías de un instante son dos
documentos firmados distintos.

Un registro de plugin lleva `id`, `name`, `version`, `description`,
`license`, `capabilities`, `repository_url`, `source`, `icon_url`,
`downloads`, `stars`, `updated_at`, `download_url`,
`platform_downloads` y `releases[]`. El JSON Schema completo es
`astra-registry/schema/index-v1.json`; es
`additionalProperties: false` y es la autoridad sobre la lista de
campos.

Dos reglas vale la pena repetir porque un verificador depende de
ellas:

* **`releases[]` es la mitad autoritativa**, la más nueva primero por
  precedencia semver. Cada release tiene `version`, `published_at`,
  `release` (`{kind: "github_release", repo, tag}` o
  `{kind: "direct", base_url}`) y `artifacts` (clave de plataforma →
  `{url, filename, sha256, size}`).
* **Los campos planos son una proyección** de `releases[0]`,
  calculada en la misma pasada del generador, así que no pueden
  discrepar de ella. `version`, `platform_downloads` y `download_url`
  existen porque el daemon que se distribuye lee exactamente esos.

Claves de plataforma: `linux-x64`, `windows-x64`, `noarch`, más las
reservadas `linux-arm64`, `windows-arm64`, `macos-x64`,
`macos-arm64`. Un artefacto `noarch` se escribe bajo **cada clave de
plataforma soportada**, así que ningún cliente necesita conocer la
palabra (`PLATFORM_KEYS_FOR_NOARCH = ["linux-x64", "windows-x64"]`).

`downloads` y `stars` son siempre `0`. Este registro no cuenta nada.

Las **entradas en staging** — un listado cuyo release existe sobre el
papel pero todavía no tiene digest de artefacto — se marcan
`staging: true`, se **omiten de `platform_downloads` y
`download_url`**, y no son instalables por construcción: sin digest,
sin instalación.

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

Las notas de una versión como archivo, `signed.plugins[].releases[].notes_file`, son:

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

### 5.2 El digest del artefacto, y hacia dónde pueden apuntar las URL

`artifacts.<key>.sha256` es el `sha256` del archivo `.astraplugin`
completo — el mismo número que el sujeto de la attestation y lo que
hashea el daemon
([`bundle-v2.md` §3.1](bundle-v2.md#31-digest-del-artefacto)). `size` es la
longitud de ese archivo; el schema la limita a 256 MiB.

Cada URL de artefacto **DEBE** ser `https://` y **DEBE** estar bajo el
prefijo que implica su propio objeto `release`:

* `github_release` →
  `https://github.com/<repo>/releases/download/<tag>/`,
* `direct` → el `base_url` del release,

y **DEBE** terminar en el `filename` declarado. Esto se aplica en
`astra-registry/tools/validate.mjs`, no mediante un patrón de schema,
porque un patrón que solo pudiera describir GitHub hacía inexpresable
el caso autoalojado. `direct` existe para catálogos autoalojados y de
staging; la política lo mantiene fuera del catálogo público.

### 5.3 Determinismo — la propiedad en la que se apoya un auditor

El miembro `signed` de `index.json` se genera a partir de
`plugins/**` por `tools/build-index.mjs` y **no lee ningún reloj**:
mismas fuentes + misma serial → mismos bytes. Claves ordenadas por
unidad de código UTF-16, plugins por id, releases por semver.
`--check` falla si el archivo confirmado difiere en un byte, y la CI
lo ejecuta.

`issued_at`/`expires_at` los añade `bot/sign-index.mjs` en el momento
de firmar, no el generador, por dos razones: son propiedades de la
*publicación*, y un generador que leyera un reloj no podría
reproducirse. Esto es lo que hace posible en absoluto la auditoría del
§8 — un tercero puede reconstruir el contenido del catálogo a partir
del árbol git y compararlo con lo que se firmó.

### 5.4 Serial

* **Monótona**, derivada de `git rev-list --count HEAD -- plugins` en
  la rama por defecto. Nunca leída-e-incrementada de un archivo: dos
  merges en el mismo minuto leen ambos *N* y escriben ambos *N+1*, y
  el segundo deshace en silencio el incremento del primero. Un conteo
  de commits es una propiedad de la historia, así que los merges
  concurrentes obtienen valores distintos por construcción. Limitar
  por ruta significa que un commit de docs no mueve el número de
  versión del catálogo.
* Un verificador mantiene un **piso de serial** por URL de catálogo y
  rechaza cualquier cosa por debajo. El piso es
  `max(en memoria, en disco)` y vive en estado que posee el daemon,
  con MAC (`astra.registry.state/1`), **no** en la caché del índice:
  la caché es una conveniencia que puede borrarse en cualquier
  momento, y el piso es una decisión de seguridad que debe sobrevivir
  exactamente al borrado que realizaría un atacante. Es monótono *en
  código*, así que corromper el archivo de estado reinicia el archivo
  y no el proceso en ejecución.

Tres documentos, tres reglas de serial, y las diferencias son
deliberadas:

| documento | se acepta cuando | por qué |
|---|---|---|
| `trust.json` | **estrictamente mayor** que lo que se tiene | solo cambia en una rotación de clave, así que "misma serial, bytes distintos" es un intento de rollback y nada más |
| `index.json` | **no por debajo** del piso | republicación ordinaria |
| `revocations.json` | **mayor o igual** en disco; una serial **estrictamente mayor** reemplaza el conjunto, una menor-o-igual solo puede **añadir** | la lista se refirma según un calendario para mantenerse dentro de su ventana de 7 días; rechazar la igualdad bloquearía instalaciones cada semana tranquila. "Misma serial, menos entradas" es un replay, y solo-añadir lo derrota |

El MAC del archivo de estado es una **alarma, no un límite**: la clave
vive en el mismo directorio 0700 que el archivo que autentica, así
que un atacante que pueda leer ese directorio puede falsificarlo. Sube
el listón de "editar un archivo" a "encontrar y usar la clave". El
límite real es el directorio — un hermano de `plugins/`, nunca un
hijo, así que el sujeto de estas decisiones no es también su autor.

### 5.5 Actualidad, y la asimetría que más importa

| documento | TTL | qué cuesta la obsolescencia |
|---|---|---|
| `index.json` | **30 días** (`CATALOG_TTL_DAYS` / `CATALOG_MAX_AGE_DAYS`) | un **banner**. Browse dice que el catálogo es viejo. **Los registros en caché fijados por digest siguen siendo instalables.** |
| `revocations.json` | **7 días** (`REVOCATION_TTL_DAYS` / `REVOCATION_MAX_AGE_DAYS`) | un **bloqueo duro** de nuevas instalaciones |

Esta asimetría es toda la política de actualidad, y se deriva de para
qué sirve cada documento. Un registro de catálogo es un *digest*, y un
digest no caduca: un atacante que congele el registro para que
mantengas un registro que ya verificaste no gana nada. Una lista de
retirada es lo contrario — "seguir adelante" ahí significa "seguir
instalando algo que quizá ya hayamos retirado" — así que esa es el
bloqueo:

> `REVOCATIONS_STALE: Astra can't check whether this plugin has been withdrawn.
> The withdrawal list it has is N days old and Astra will not install with one
> older than 7 days. Reconnect to the network and try again. Plugins already
> installed keep running.`

Nota la última frase. La obsolescencia nunca detiene un plugin que ya
está en ejecución.

Códigos de veredicto que emite un cliente conforme, más severo primero
(`IndexVerdict::code`):

| código | significado |
|---|---|
| `SIGNATURE_INVALID` | se ofrecieron firmas y ninguna la hizo una clave de confianza. **El único código que significa manipulación.** No hay ningún reloj involucrado en llegar a él, así que ningún reloj puede excusarlo. |
| `SIGNATURE_KEY_EXPIRED` | una clave delegada lo firmó, fuera de su ventana, juzgado con un `Date` de servidor en mano (así que el desfase no es una explicación) |
| `CLOCK_SKEW` | el reloj de esta máquina y las marcas de tiempo del documento no pueden estar ambos en lo correcto, y la firma verificó — así que el reloj es el sospechoso |
| `CATALOG_STALE` | pasado `expires_at` |
| `FRESHNESS_UNKNOWN` | sin `issued_at` y sin `expires_at` — un catálogo local escrito a mano |
| `UNSIGNED` | sin firmas, o sin ancla de confianza contra la que comprobarlas |

`SIGNATURE_INVALID` y `SIGNATURE_KEY_EXPIRED` son **rechazos**: el
documento no se lee en absoluto, y no se ofrece ningún respaldo en
caché para él. `UNSIGNED` no es un rechazo — es el estado previo a la
ceremonia del mundo y de cada catálogo local — pero nunca puede
ascender un registro a totalmente confiable.

De **dónde** se obtuvo un documento nunca es una entrada. Se cree en
un catálogo porque una clave delegada lo firmó; `plugins.registry_url`
es configuración ordinaria y se espera que el catálogo cambie de host.
La ruta de verificación del daemon no contiene ninguna comprobación de
nombre de host y no debe adquirir una.

## 6. `revocations.json`

### 6.1 Forma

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

Generado a partir de un archivo por advisory bajo
`astra-registry/tools/revocations/` por `tools/build-revocations.mjs`;
un advisory se convierte en una entrada por cada clave que nombra, y
cada entrada lleva el id, severidad, acción, motivo y URL del
advisory, porque un cliente muestra exactamente uno de ellos — el
primero que coincida — y cada uno debe valerse por sí mismo. Las
entradas se ordenan por `(kind, value)`, así que el documento es
determinista.

### 6.2 El vocabulario de tipo (kind)

`RevocationKind` en `astra-daemon/src/plugins/trust.rs` es la
autoridad; la tabla `KINDS` del registro existe para que un registro
no pueda publicar un kind que el daemon ignoraría en silencio — un
kind desconocido es una retirada que no ocurre.

| kind | `value` | coincide con |
|---|---|---|
| `digest` | 64 hex minúscula | `sha256` de un `.astraplugin` completo, comparado sin distinguir mayúsculas |
| `binary` | 64 hex minúscula | `sha256` de un **archivo `entry.command` resuelto** |
| `id` | id del plugin | cada versión de ese plugin |
| `id_version` | `<id>@<semver>` | ese release exacto |
| `version_range` | id del plugin + ventana `versions` | ver §6.3 |
| `identity` | `github:owner/repo` o `origin:host` | una identidad de publicador fijada |
| `publisher_key` | un id de clave | el `signer_key_id` de un registro de confianza |

`action` es `block_install`, `disable` o `warn`. `warn` no bloquea una
instalación; `disable` también detiene y desactiva una copia ya
instalada. `severity` (`critical` / `high` / `moderate` / `low`) es
solo informativa — ningún comportamiento depende de ella.

`reason` se muestra a un usuario **textualmente** en una notificación
que el daemon marca como persistente, así que el generador rechaza
texto que contenga overrides bidi o joiners de ancho cero, y lo limita
a 300 caracteres.

### 6.3 Ventanas de versión

La forma y semántica de OSV: `introduced` es **inclusivo**, `fixed` es
**exclusivo**, ambos opcionales, y `{}` significa toda versión — lo
que hace de `version_range` una generalización estricta de `id`.
`introduced == fixed` no cubre nada y se rechaza en el momento de
construir.

El orden es la precedencia semver estándar, así que
`1.0.0-rc.1 < 1.0.0`: un advisory que diga "corregido en 1.0.0" no
debe dejar a `1.0.0-rc.1` sin revocar. Los metadatos de build se
ignoran (semver §10). **Un string de versión que ninguno de los dos
lados pueda analizar está *dentro* de la ventana** — la alternativa es
que `version = "totally-fine"` se cuele por cualquier límite que un
advisory pudiera expresar, y el atacante elige ese string.

### 6.4 La verificación es estricta, a diferencia de la del catálogo

`verify_index_document` devuelve un veredicto gradual;
`verify_revocations_document` devuelve `Err`. Sin ancla de confianza,
sin firma, una firma de un desconocido, o una firma de una clave fuera
de su ventana son todos fallos. Una lista de retirada solo se
consulta para *rechazar* algo, así que un documento que nadie puede
atribuir tiene exactamente una lectura segura — "esto no es una lista
de retirada" — y devolverlo como un conjunto vacío sería el resultado
preferido del atacante, alcanzable sirviendo cualquier archivo en
absoluto.

La ausencia de una lista utilizable se maneja un nivel por encima, con
el bloqueo de 7 días (§5.5). Eso, y no un parser permisivo, es lo que
evita que una caída del registro se convierta en una pérdida
silenciosa de aplicación.

Una lista en caché se **vuelve a verificar en cada carga**, nunca se
confía solo porque este daemon la escribió alguna vez — lo que le
permite a la copia en caché ser una entrada de nivel instalación, y
por qué una rotación de clave retira la lista en caché en el mismo
momento en que retira una en vivo.

### 6.5 La brecha del sideload, cerrada en el origen

Un advisory solo por digest deja un agujero por defecto: retirar por
digest, y un usuario puede desinstalar (descartando el registro de
confianza del que se leyó el digest), copiar `plugin.toml` y el
binario a un directorio, y hacer sideload del mismo código. Un
directorio no tiene archivo, así que no tiene digest de paquete ni
firmante.

El generador por tanto **rechaza un advisory cuyas entradas se basen
todas en algo que un directorio no puede tener.** Al menos una entrada
**DEBE** ser de tipo `binary`, `id`, `id_version` o `version_range`.
`identity` y `publisher_key` explícitamente no cuentan.

Cinco puntos de aplicación consumen la lista: instalación (§5.3-A.4
del plan), resolución de actualización, la vía de importación, la vía
de sideload, y la intersección periódica de la lista con los plugins
instalados por `artifact_sha256` registrado.

## 7. Procedencia — lo que comprueba el registro que el daemon no puede

### 7.1 En la ingesta (bot del registro, `bot/lib/attestation.mjs`)

1. `gh attestation verify <file> --repo <repo> --signer-workflow <path>
   --format json`. Esto demuestra que un workflow en ese repositorio
   compiló estos bytes y que Sigstore lo registró.
2. **El digest del sujeto de la attestation DEBE ser igual al
   `sha256` del artefacto** — el tercero de los tres lugares de ese
   número (`E_ATTESTATION_SUBJECT_MISMATCH`).
3. El repositorio de origen del certificado DEBE ser
   `https://github.com/<repo>` (`E_ATTESTATION_REPO_MISMATCH`).
4. El **SHA de commit del workflow reutilizable resuelto** se relee
   del certificado y DEBE aparecer en `reusable_workflow_shas` de
   `trust.json` (`E_WORKFLOW_NOT_ALLOWED`). Un SHA faltante es un
   fallo, no un valor por defecto (`E_ATTESTATION_INVALID`).

El paso 4 es lo que hace que una etiqueta `@v1` mutable sea inutilizable
como cadena de suministro: una etiqueta puede reapuntarse a cualquier
commit y la attestation seguiría nombrando el repositorio y archivo de
workflow correctos. Cambiar esa lista blanca es una ceremonia de clave
raíz.

Esa lista blanca ya existe: el `trust.json` firmado nombra dos commits
desde que la etiqueta se movió el 2026-08-19 — al que apunta
`plugin-release/v1`, y al que apuntaba antes —, y esta página no nombra
ninguno, porque un SHA copiado a una especificación es una copia del remoto
que nadie compara. Así que
`E_TRUST_UNPROVISIONED` ya no detiene la ingesta, y el paso 4 está
activo — un build producido por cualquier otro workflow se rechaza con
`E_WORKFLOW_NOT_ALLOWED`. La mitad del lado del daemon sigue fallando
cerrada por una razón distinta: el propio catálogo no lleva firma
(§0.1).

### 7.2 No implementado: la contrafirma por release

`PRODUCTION_PLAN` §5.2 especifica una contrafirma por release sobre

```
SHA256("astra-registry-countersign-v1" ‖ 0x00 ‖ id ‖ 0x00 ‖ version ‖ 0x00 ‖ platform ‖ 0x00 ‖ artifact_sha256)
```

**Nada calcula ni comprueba esto hoy.** El string aparece en el plan y
en ningún lugar de ninguno de los tres repositorios. La autenticidad
de un registro hoy proviene de la firma del sobre del índice, que
cubre todo el catálogo. No implementes un verificador contra esta
sección esperando encontrar tal campo.

### 7.3 Lo que hace el daemon en su lugar

El daemon no realiza **ninguna** verificación de Sigstore: las
attestations se comprueban en la CI del bot, donde existen la red, la
API de GitHub y `gh`. Localmente hace dos cosas, y su combinación es
lo que acota una compromisión de la clave del registro a "publicar
plugins nuevos":

* **Fijado TOFU.** En la primera instalación registra la identidad
  que declaró el listado (`{kind: "github", repo}` o
  `{kind: "origin", host}`). Una actualización cuya identidad
  difiera es un **bloqueo duro sin anulación, nunca**.
* **Vinculación URL-vs-identidad.** La URL del artefacto debe vivir
  bajo el espacio de nombres de releases del repositorio fijado,
  comparado en host y prefijo de ruta tras la resolución de
  redirecciones. La identidad es el repo que **declara** el registro,
  nunca el repo que implica la URL — derivarla de la URL haría la
  comprobación tautológica en una primera instalación.

Riesgo residual, indicado porque la UI no debe exagerar: `identity` es
un string que afirma el registro. Una clave de índice comprometida
puede publicar un registro con una identidad verdadera y un bloque de
procedencia fabricado. La comprobación de URL obliga a que los bytes
vengan del espacio de nombres de releases del repo fijado; una
compromisión de repo más registro derrota ambas.

## 8. El procedimiento de auditoría

Todo en el catálogo publicado es verificable por un tercero sin acceso
a ninguna clave privada. Este es el procedimiento. Los pasos marcados
**tooling** tienen un script en `astra-registry`; los pasos marcados
**manual** todavía no, y el `registry/tools/audit-index.sh` nombrado
en `PRODUCTION_PLAN` §5.5 **no existe hoy** — se describe aquí como el
procedimiento que automatizará.

**A. Reproducir el contenido del catálogo.** *(tooling)*

```sh
git clone <registry repo> && cd astra-registry
node tools/build-index.mjs --check          # byte-identical regeneration
node tools/build-revocations.mjs --check
node tools/validate.mjs                     # schema + URL pinning + digests
```

Luego compara el miembro `signed` publicado contra el regenerado,
ignorando solo `issued_at` y `expires_at` (§5.3). Cualquier otra
diferencia es un catálogo que no coincide con su propia historia git.

*Lo que esto imprime hoy* (verificado al escribir este documento):
ambas ejecuciones de `--check` reportan "byte-identical to a fresh
generation" en la serial 1 con 0 firmas, y `validate.mjs` **falla** —
los once listados son entradas en staging sin digest de artefacto, lo
cual rechaza a menos que se pase `--allow-staging`. Esa es la
respuesta correcta para un catálogo cuyos plugins todavía no se han
liberado, y es la razón por la que nada en él es instalable.

**B. Comprobar la cadena de firmas.** *(tooling)*

```sh
node bot/sign-index.mjs --verify registry/v1/index.json --trust registry/v1/trust.json
```

y, a mano, que `trust.json` verifica bajo una clave en
`registry/v1/root.json` cuya huella coincide con la que registra tu
binario de Astra. Recalcula de forma independiente si prefieres:
`SHA-256(domain ‖ 0x00 ‖ JCS(signed))`, verificación Ed25519, según
§2–§3.

*Lo que esto imprime hoy:* `FAIL … no trusted key was supplied
(offered: none; trusted: none)` — no hay ningún `trust.json` que pasar
ni ninguna raíz con la que verificar uno (§0.1). Un verificador que
reportara cualquier otra cosa contra el árbol actual estaría
mintiendo.

**C. Comprobar la serial y la ventana.** *(manual)* `serial` debe ser
≥ la última que viste; `expires_at − issued_at` debe ser 30 días para
el catálogo y 7 para la lista de retirada; `key_id` debe ser una clave
que nombre `trust.json` con una ventana que contenga `issued_at`.

**D. Comprobar cada artefacto contra el registro de transparencia
público.** *(manual)* Para cada release del índice — `<…>` son
marcadores de posición leídos del registro del índice, así que estos
dos comandos son una plantilla, no algo para copiar y pegar tal cual:

```sh
curl -fL -o a.astraplugin "<artifacts.<key>.url>"
sha256sum a.astraplugin                     # must equal artifacts.<key>.sha256
gh attestation verify a.astraplugin \
   --repo <release.repo> \
   --signer-workflow <AstraPlugins>/.github/workflows/plugin-release.yml \
   --format json
```

`--repo` es el repositorio del **autor**, de `release.repo` del
registro del índice. `--signer-workflow` es el workflow
**reutilizable compartido** que lo compiló — el mismo al que
`astra-plugin init-ci` fija al llamador, que el bot mantiene como
`DEFAULT_SIGNER_WORKFLOW` en `astra-registry/bot/ingest.mjs` y que se
comprueba contra un archivo que existe en
`AstraPlugins/.github/workflows/`. Toma el string exacto de esa
constante en lugar de reconstruirlo; una ruta transpuesta no coincide
con ninguna attestation en absoluto, y entonces cada artefacto
honesto parece no tener ninguna.

`gh attestation verify` obtiene el paquete Sigstore para ese digest de
artefacto y lo comprueba contra la raíz de confianza de Sigstore,
**incluyendo la prueba de inclusión en el registro de transparencia
Rekor**. A partir de su salida JSON, verifica a mano lo que verifica
el bot en la ingesta (§7.1): el digest del sujeto es igual al digest
del archivo, el repositorio de origen es el repo que nombra el índice,
y el SHA de commit del workflow firmante resuelto está en
`reusable_workflow_shas` de `trust.json`.

Un registro que el registro publicó para un artefacto **sin**
attestation, o uno cuya attestation nombra un repositorio distinto, es
exactamente la detección a posteriori para la que existe este
procedimiento: nada impide que una clave de registro comprometida
publique un plugin *nuevo*, y la auditabilidad es toda la mitigación.

**E. Comprobar el paquete mismo.** *(tooling)* Ejecuta
[`bundle-v2.md` §13](bundle-v2.md#13-el-algoritmo-de-verificación) sobre
el archivo descargado, y confirma que su `MANIFEST.json`
`plugin_id`, `version`, `platform` y `permissions_hash` concuerdan con
el registro del índice.

## 9. Resumen de lo que está en vigor hoy

| propiedad | estado |
|---|---|
| formatos de documento, sobre, construcción de firma, perfil JCS | implementado en ambos extremos, probado de forma cruzada por fixture |
| claves raíz | **aprovisionadas** el 2026-08-11 — las mismas dos en ambos lados |
| `trust.json` | **firmado** bajo `astra-root-2026a`, delegando en `astra-index-2026a` y con un commit de workflow en lista blanca |
| firmas de `index.json` / `revocations.json` | arrays vacíos en el árbol confirmado, a propósito, y ningún cliente los lee; las copias que reciben los clientes (`signed`, Pages) están **firmadas** con `astra-index-2026a`: el catálogo desde el 2026-09-20, la lista de retirada en Pages desde el commit de astra-registry `654b942` (2026-10-05) |
| veredictos de catálogo, pisos de serial, actualidad, manejo de reloj | implementado en el daemon y bajo prueba |
| vocabulario de revocación, coincidencia, cinco puntos de aplicación | implementado y **en vigor**: una compilación por defecto aplica las retiradas desde su primera obtención de una lista con firma válida, y Pages sirve una desde `654b942` |
| comprobación de attestation de compilación en la ingesta | implementado y activo; la lista blanca de workflow viene del `trust.json` firmado |
| contrafirma por release | especificada solo en el plan; **sin implementación** |
| `audit-index.sh` | no existe; el §8 es el procedimiento manual |

---

*Fuentes comprobadas al escribir este documento:
`astra-registry/schema/{index-v1,version-v1,plugin-v1}.json`;
`astra-registry/tools/lib/canonical.mjs`; `astra-registry/tools/lib/revocations.mjs`;
`astra-registry/tools/build-index.mjs`; `astra-registry/bot/lib/sign.mjs`;
`astra-registry/bot/sign-index.mjs`; `astra-registry/bot/lib/attestation.mjs`;
`astra-registry/registry/v1/{root,index,revocations}.json`;
`astra-registry/SECURITY.md`;
`Astra/astra-rs/astra-daemon/src/plugins/trust.rs`;
`Astra/astra-rs/astra-daemon/src/plugins/registry_client.rs`;
`Astra/astra-rs/astra-daemon/src/plugins/manager.rs` (`refresh_revocations`).*
</content>
