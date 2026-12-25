> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../../en/5-publish/release-with-ci.md) maßgeblich.

# Mit CI veröffentlichen

Diese Seite ist jetzt Teil von [Ein Plugin veröffentlichen](../publishing.md).

Diese Seite ist die Referenz des gemeinsamen Workflows, den `astra-plugin init-ci --reusable` aufruft.

## Was CI tut

Dieser Abschnitt beschreibt `.github/workflows/plugin-release.yml`, so
wie es in diesem Repository auf `master` geschrieben steht, bei dem
Commit, auf den `plugin-release/v1` zeigt — dem Commit, den deine
`release.yml` aufruft.

Drei Jobs, und die Aufteilung ist die Sicherheitseigenschaft.

| Job | Führt deinen Code aus | Hält ein Schreib-Token | Was er tut |
|---|---|---|---|
| **plan** | **nein** | ja | Liest `plugin.toml` mit Pythons `tomllib` als *Daten*, prüft tag == version, entscheidet die Build-Matrix, erstellt das Entwurfs-Release |
| **build** (Matrix) | ja | **nein** | `astra-plugin check --strict`, `astra-plugin build`, verify, entpacken, prüft die glibc-Untergrenze und die Eigenständigkeit des TypeScript-Bundles |
| **publish** | nein | ja | Leitet jeden Digest selbst neu ab, schreibt `SHA256SUMS.txt`, bezeugt, lädt hoch, hebt den Entwurfsstatus des Release auf |
| **notify** | nein | **nein** — nur `id-token: write` | Schickt der Astra-Registry ein Wecksignal, sobald das Release öffentlich ist, ohne Wiederholung; lässt den Lauf nie scheitern |

`plan` führt nie etwas außerhalb des Repositorys aus — keine
Submodule, keine in `.git/config` persistierten Zugangsdaten. `build`
führt deine `build.rs` und deine Lifecycle-Skripte aus und hat kein Token
zu stehlen. `publish` lädt die Artefakte herunter, hasht sie selbst und
bezeugt, was es gehasht hat.

Die Matrix wird aus der Sprache deines Plugins bestimmt: `linux-x64` +
`windows-x64` + `macos-arm64` für Rust, ein einzelner `noarch`-Zweig für TypeScript und
Python.

Bei Rust grenzt `[platform] os` in der `plugin.toml` das ein: `os = ["windows"]` baut nur `windows-x64`, `os = ["linux", "macos"]` baut `linux-x64` und `macos-arm64`, und ein fehlendes oder leeres `os` baut alle drei. Gültige Werte sind `linux`, `windows` und `macos`; jeder andere Wert stoppt das Release in `plan`, bevor ein Build startet. Ein TypeScript- oder Python-Plugin bekommt sein eines `noarch`-Bundle, das jedem System angeboten wird, außer `os` lässt ein System aus: Dann bekommt es je ein Bundle für jedes genannte System, und den anderen wird es nicht angeboten.

### Das Wecksignal an die Registry: `notify`

Sobald Ihr Release öffentlich ist, sendet `notify` eine Anfrage an den
Minice-Plugin-Dienst: ein GitHub-OIDC-Token für die Audience
`https://api.minice.ai/plugins/v1/author` und den festen Body
`{"schema":"astra.plugins.author-wake/1"}`. Sonst nichts — Tag,
Repository und Commit erfährt der Dienst nur aus den signierten Claims des
Tokens selbst. So beginnt die Registry sofort mit Ihrem Tag, statt erst beim
nächsten Nachsehen.

- Er **kann Ihr Release nicht scheitern lassen.** Jede Ablehnung, jeder Ausfall
  und jedes Timeout endet grün; das Log zeigt nur den HTTP-Status und das Schema
  der Antwort oder das Ablehnungs-Token, mehr nicht.
- Er hält `id-token: write` und sonst nichts, checkt nichts aus, lädt nichts
  herunter und führt nichts von Ihrem Code aus. Ihre `release.yml` gewährt
  `id-token: write` schon für die Attestation, an ihr ändert sich also nichts.
- Aus einem Fork, aus einem privaten oder internen Repository und in einem Lauf,
  den kein Tag-Push gestartet hat, sendet er nichts.
- `wake-registry: false` unter `with:` schaltet den Weckruf ab; die Registry
  findet den Tag trotzdem selbst, nur später.

### Was auf dem Release landet

| Asset | |
|---|---|
| `<id>-<version>-linux-x64.astraplugin` | eines pro Plattform-Schlüssel |
| `<id>-<version>-windows-x64.astraplugin` | |
| `<id>-<version>-macos-arm64.astraplugin` | gebaut auf `macos-15`; der Build prüft arm64-Mach-O und eine gültige Code-Signatur |
| `<id>-<version>.sigstore.jsonl` | das Attestation-Bundle, sodass ein Nutzer ohne Netzwerkzugriff auf GitHub trotzdem prüfen kann |
| `SHA256SUMS.txt` | dieselben Digests, die die Registry aufzeichnet |

Das Release wird erst sichtbar, wenn jedes Asset angehängt ist.

### Reproduzierbarkeit

`astra-plugin build --reproducible` stellt deterministisches Packen
sicher: sortierte Einträge, ein fester mtime, eine feste
Kompressionsstufe. Zwei Builds aus denselben Eingaben erzeugen denselben
sha256. CI führt bei jedem Release einen Reproduzierbarkeits-Kanarienvogel
aus, was den Nachbau durch Dritte aussagekräftig macht.

## Was schiefgehen kann

| Symptom | Ursache |
|---|---|
| Der Workflow startet nie | `on: push: tags:` und `tag-prefix:` stimmen nicht überein. Ein Glob, das enger als das Prefix ist, feuert nie |
| „tag does not match the manifest version" | `astra-plugin version <v>` ausführen und committen, bevor du taggst |
| Der Linux-Build scheitert an einem fehlenden Header | `linux-packages: "libasound2-dev pkg-config"` im aufrufenden Workflow setzen |
| Das Bundle ist unbezeugt | Das Repository ist privat |
| `MODULE_NOT_FOUND` beim ersten Start | Eine TypeScript-Abhängigkeit, der der Bundler nicht folgen konnte. CI prüft dagegen; kontrolliere die Externals des Bundlers |
| Ein glibc-Fehler auf der Maschine eines Nutzers | Etwas im Archiv braucht ein Symbol oberhalb von `GLIBC_2.39`. CI prüft auch das |
| `invalid value workflow reference` bevor irgendein Job startet | Das Pinning nennt einen Commit, der `plugin-release.yml` nicht trägt. `astra-plugin init-ci` erneut ausführen, um auf `plugin-release/v1` neu zu pinnen |

Mehr: [Fehlerbehebung](../6-operate/troubleshooting.md).
</content>
