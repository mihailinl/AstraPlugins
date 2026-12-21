> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../../en/reference/cli.md) maßgeblich. Die englische Seite ist GENERIERT von `tools/docgen/cli.py` — diese Übersetzung ist eine von Hand gepflegte Momentaufnahme davon, keine weitere generierte Kopie.

# CLI-Referenz

`astra-plugin 0.5.0`. Jedes Flag unten wurde aus der Binärdatei gelesen,
diese Seite kann also keine Option beschreiben, die nicht existiert. Die
Quelle ist
[`astra-plugin-cli/src/main.rs`](../../../astra-plugin-cli/src/main.rs).

Astra Plugin Development CLI

## Überall

| Option | Beschreibung |
|---|---|
| `--json` | Gibt ein einzelnes JSON-Dokument statt menschenlesbarer Ausgabe aus. Fortschrittszeilen werden unterdrückt, sodass die Ausgabe sicher zu pipen ist |
| `-h, --help` | Hilfe ausgeben |
| `-V, --version` | Version ausgeben |

## Befehle

| Befehl | Aliase | Was er tut |
|---|---|---|
| [`new`](#astra-plugin-new) | `create` | Erstellt ein neues Plugin-Projekt aus einer Vorlage |
| [`dev`](#astra-plugin-dev) | — | Startet ein Plugin im Dev-Modus (Sideload in das laufende Astra + Hot-Reload) |
| [`build`](#astra-plugin-build) | — | Baut ein Plugin zu einem verteilbaren .astraplugin-Bundle |
| [`sign`](#astra-plugin-sign) | — | Hängt das auslaufende In-ZIP-SIGNATURE/PUBKEY-Paar an ein gebautes Bundle an |
| [`verify`](#astra-plugin-verify) | — | Verifiziert ein gebautes .astraplugin-Bundle und gibt seine Digests aus |
| [`test`](#astra-plugin-test) | — | Führt die Conformance-Suite gegen einen echten Plugin-Prozess aus |
| [`doctor`](#astra-plugin-doctor) | — | Beantwortet in einem Befehl jede Frage, die gestellt wird, wenn ein Plugin nicht startet: Toolchains, der Daemon, das Manifest, der Einstiegspunkt, Permissions, der Platform-Block, der Release-Workflow |
| [`logs`](#astra-plugin-logs) | — | Liest die Ausgabe eines Plugins vom Daemon, der es gestartet hat |
| [`check`](#astra-plugin-check) | `validate` | Prüft ein Plugin-Manifest, Config-Schema und Release-Workflow |
| [`init-ci`](#astra-plugin-init-ci) | — | Schreibt .github/workflows/release.yml, gepinnt auf einen Commit des wiederverwendbaren Astra-Workflows. Erneut ausführen, um das Pinning zu aktualisieren; es behält deine Inputs |
| [`version`](#astra-plugin-version) | — | Setzt die Version in plugin.toml und jedem anderen Manifest auf einmal |
| [`publish`](#astra-plugin-publish) | — | Dieses Release veröffentlichen und einreichen: prüfen, taggen, warten, einreichen |
| [`keygen`](#astra-plugin-keygen) | — | Erzeugt das OPTIONALE Ed25519-Schlüsselpaar, das `astra-plugin sign` verwendet |

### Es gibt kein `astra-plugin login`

Es gibt **kein `login`**. Ein Plugin listen zu lassen läuft über einen
Browser, in dem der Autor bereits angemeldet ist — die Registry liest
bezeugte Bundles von einem GitHub-Release und verifiziert jedes von
Grund auf, eine Einreichung trägt also nur ein Repository und ein Tag
und sonst nichts. Das bedeutet keinen
Schlüsselbund, mit dem integriert werden müsste, keine Zugangsdaten-Datei,
die durchsickern könnte, und kein Token in einer Shell-Historie. Ein
`login` hier wäre ein Zugangsdaten-Speicher, gebaut, um etwas zu halten,
nach dem nichts fragt.

**Geändert am 2026-09-24, CLI 0.4.0 (Vertrag ROLL-47, Zeile C3).** Dieser
Absatz sagte früher zusätzlich „kein zweites Konto zu erstellen", und ab
diesem Release stimmt das nicht mehr. Ein Repository wird jetzt an ein
Minice-Konto mit `publish:plugin` gebunden (seit Vertrag 4.0.0, 2026-10-10):
Der Autor erzeugt im Panel, dort bei
diesem Konto angemeldet, ein Binding-Token, und `init-ci --binding <token>`
schreibt es in die Owner-Datei. Der Rest gilt weiter, und C26 hält ihn fest —
diese CLI hat weiterhin kein `login`, speichert keine Zugangsdaten und ruft
keinen Dienst auf: Das Token ist öffentlicher Text in einer Datei, und das
Panel ist eine Seite, die `publish` im eigenen Browser des Autors öffnet.

**Ergänzt 2026-12-01, der Agentenschlüssel (Vertrag 6.46.0, ID-78).** Ab dieser Version gilt der letzte Satz mit einer Ausnahme, und nur, wenn der Nutzer es mit `--agent-key` verlangt, den Schlüssel in `ASTRA_AGENT_KEY` oder auf stdin. Dann, und nur dann, ruft sie zwei Dienste auf: minice-id, um den Schlüssel gegen ein höchstens fünf Minuten gültiges Zugriffstoken zu tauschen, und den Plugin-Dienst, um eines der zwei Dinge zu tun, die ein Schlüssel kann — eine Bindung ausstellen (`init-ci --agent-key`) oder ein Release einreichen (`publish --agent-key`). Sie speichert weiterhin nichts: keine Schlüsseldatei, keinen Token-Cache, kein Login. Beide Aufrufe und der Umgang mit dem Schlüssel stehen in `src/agent_key.rs`, und C26 hält den HTTP-Client jetzt auf diese eine Datei beschränkt. Ohne Schlüssel gilt alles oben Gesagte unverändert.

## astra-plugin new

Auch geschrieben als `astra-plugin create`.

Erstellt ein neues Plugin-Projekt aus einer Vorlage

```
Usage: astra-plugin new [OPTIONS] <NAME>
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `<NAME>` | Plugin-Name (Kleinbuchstaben, Bindestriche erlaubt) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `-l, --lang <LANG>` | Programmiersprache (Default `rust`) |
| `-t, --template <TEMPLATE>` | Was für ein Plugin das ist. Wählt die Capabilities und den Beispielcode; `--capabilities` überschreibt die implizierte Capability-Menge (Default `tool`; eines von `tool`, `tts`, `stt`, `stt-streaming`, `ai-provider`, `ui`, `desktop-widget`, `native-widget`, `action-trigger`, `client`, `blank`) |
| `--ui <UI>` | Frontend unabhängig von der Backend-Sprache (Standard `vanilla`; `vanilla`, `react`) |
| `-c, --capabilities <CAPABILITIES>` | Capabilities (kommagetrennt: tools, tts, stt, wakeword, ai_provider, web_search, client, actions, triggers, ui_contributions, event_handlers, dom_access). Überschreibt, was auch immer --template impliziert |
| `-o, --output <OUTPUT>` | Ausgabeverzeichnis (Default: ./<name>) |

## astra-plugin dev

Startet ein Plugin im Dev-Modus (Sideload in das laufende Astra + Hot-Reload)

```
Usage: astra-plugin dev [OPTIONS] [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis) (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Daemon-gRPC-Adresse. Standardmäßig der Port, den der laufende Daemon in <config>/daemon.port geschrieben hat, sonst 127.0.0.1:32000 |
| `--standalone` | Startet den Plugin-Prozess direkt, statt den Daemon zu bitten. Das Plugin kann sich so nicht bei Astra registrieren — siehe den ausgegebenen Hinweis |

## astra-plugin build

Baut ein Plugin zu einem verteilbaren .astraplugin-Bundle

```
Usage: astra-plugin build [OPTIONS] [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis) (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `-o, --output <OUTPUT>` | Ausgabedatei-Pfad. Standardmäßig <id>-<version>-<target>.astraplugin, der Name, den ein veröffentlichtes Bundle haben muss — das Target-Segment ist der Plattform-Schlüssel der Registry |
| `--target <TARGET>` | Plattform, für die dieses Bundle ist: linux-x64, windows-x64, macos-arm64, oder noarch. Standardmäßig der Host für native Plugins und noarch für TypeScript/Python |
| `--reproducible` | Stellt deterministisches Packen sicher: sortierte Einträge, mtime 1980-01-01, feste Kompressionsstufe. Zwei Builds derselben Eingaben erzeugen denselben sha256 |
| `--all-targets` | Baut jedes Bundle, das dieses Plugin braucht, um überall installierbar zu sein, wo Astra läuft. Eine Datei für TypeScript und Python (noarch); eine pro Plattform für Rust, jeweils aus eigenem `cargo build --target` |

**Versteckt: `--no-sign`.** Wird akzeptiert und fehlt in `--help`
(`#[arg(hide = true)]`). Veraltetes No-op: `build` signiert nie.
Beibehalten, weil der gepinnte Release-Workflow es übergibt, und das
Flag zu entfernen würde jeden bereits veröffentlichten Autoren-Workflow
brechen. Wird mit dem Legacy-Paar des Formats entfernt.

## astra-plugin sign

Hängt das auslaufende In-ZIP-SIGNATURE/PUBKEY-Paar an ein gebautes
Bundle an.

Ein optionaler zweiter Faktor, kein Vertrauenssignal: Astra prüft das
In-ZIP-Paar gegen einen gepinnten Astra-Publisher-Schlüssel, ein mit
deinem eigenen Schlüssel signiertes Bundle ist also genauso untrusted
wie ein unsigniertes. Was Astra dazu bringt, ein Plugin zu installieren,
ist der Registry-Eintrag, der sha256(gesamte Datei) gegensigniert, nicht
irgendein Schlüssel, den du besitzt. Sowohl dieser Befehl als auch die
Format-Einträge, die er schreibt, werden in einem zukünftigen Release
entfernt.

```
Usage: astra-plugin sign [OPTIONS] <FILE>
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `<FILE>` | Die .astraplugin, die an Ort und Stelle signiert wird |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--key <KEY>` | Liest den Ed25519-Seed von diesem Pfad statt von ~/.astra/plugin-keys/private.key. Ein Pfad, nie der Schlüssel selbst |

## astra-plugin verify

Verifiziert ein gebautes .astraplugin-Bundle und gibt seine Digests aus

```
Usage: astra-plugin verify [OPTIONS] <FILE>
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `<FILE>` | Pfad zur .astraplugin-Datei |

## astra-plugin test

Führt die Conformance-Suite gegen einen echten Plugin-Prozess aus.

Startet das Plugin so, wie der Daemon es startet, gegen einen
Mock-Daemon, der PluginHostService bedient, und ruft jeden eingehenden
Hook auf, den die Capabilities des Manifests implizieren. Ein Hook, den
`spec/hooks.yaml` als `required` markiert, darf nicht mit UNIMPLEMENTED
antworten; ein `optional`er darf das, weil UNIMPLEMENTED die Art des
Protokolls ist zu sagen „dieser Hook fehlt".

```
Usage: astra-plugin test [OPTIONS] [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis) (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--no-build` | Verwendet, was auch immer schon gebaut ist, statt zuerst zu bauen |
| `--report <REPORT>` | Schreibt den maschinenlesbaren Conformance-Report hierhin |

## astra-plugin doctor

Beantwortet in einem Befehl jede Frage, die gestellt wird, wenn ein
Plugin nicht startet: Toolchains, der Daemon, das Manifest, der
Einstiegspunkt, Permissions, der Platform-Block, der Release-Workflow

```
Usage: astra-plugin doctor [OPTIONS] [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis). Projektprüfungen werden übersprungen, wenn dort keine plugin.toml liegt (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Zu prüfende Daemon-gRPC-Adresse |

## astra-plugin logs

Liest die Ausgabe eines Plugins vom Daemon, der es gestartet hat

```
Usage: astra-plugin logs [OPTIONS] [PLUGIN_ID]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PLUGIN_ID]` | Plugin-ID. Default: die plugin.id des Manifests in --path |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--path <PATH>` | Wo nach einer plugin.toml gesucht werden soll, wenn keine ID angegeben ist (Default `.`) |
| `--daemon-addr <DAEMON_ADDR>` | Daemon-gRPC-Adresse |
| `-n, --lines <LINES>` | Wie viele Tail-Zeilen angefragt werden (Default `200`) |
| `-f, --follow` | Bis Strg+C weiter pollen |

## astra-plugin check

Auch geschrieben als `astra-plugin validate`.

Prüft ein Plugin-Manifest, Config-Schema und Release-Workflow

```
Usage: astra-plugin check [OPTIONS] [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis) (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--strict` | Behandelt Warnungen als Fehler |
| `--fix` | Wendet die Fixes an, die mechanisch angewendet werden können, prüft dann erneut. Schreibt nur um, was es beweisen kann; alles andere wird weiterhin gemeldet |
| `--resolve-pin` | Fragt GitHub, ob das Release-Workflow-Pinning aktuell ist. Standardmäßig aus: `astra-plugin dev` führt bei jedem Start `check --strict` aus, und der Release-Workflow teilt der Prüfung über ASTRA_PLUGIN_WORKFLOW_SHA mit, wovon aus er läuft, sodass keines von beiden das Netzwerk braucht |
| `--tag <TAG>` | Liest die Binding-Zeile aus dem Commit dieses Tags statt aus dem Arbeitsverzeichnis, so wie die Registry es tun wird: `<tag>^{commit}` der Repository-Wurzel, egal was `plugin-dir` sagt. Nur lokales git |

## astra-plugin init-ci

Schreibt .github/workflows/release.yml, gepinnt auf einen Commit des
wiederverwendbaren Astra-Workflows. Erneut ausführen, um das Pinning zu
aktualisieren; es behält deine Inputs

```
Usage: astra-plugin init-ci [OPTIONS] [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis) (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--ref <WORKFLOW_REF>` | Ein 40-Hex-Commit zum Pinnen (wörtlich verwendet, kein Netzwerk), oder ein Ref-Name zum Auflösen. Default: das veröffentlichte Workflow-Tag, sonst der Kopf des Default-Branch |
| `--linux-packages <LINUX_PACKAGES>` | Setzt den linux-packages-Input, z. B. "libasound2-dev pkg-config". Weggelassen, wird der Wert einer bestehenden Datei behalten |
| `--offline` | Rührt nie das Netzwerk an: behält das bereits in der Datei vorhandene Pinning |
| `--reusable` | Write the caller of the Astra reusable workflow, pinned to a commit of it, instead of a workflow you own. Re-run it to upgrade the pin; it keeps your inputs. A file that already calls the reusable workflow stays that way on a re-run without this flag |
| `--binding <TOKEN>` | Schreibt `astra-binding: <TOKEN>` als erste Zeile der `.well-known/astra-plugin-owner` in der Repository-Wurzel, entfernt jede frühere Binding-Zeile in jeder Schreibweise und tut sonst nichts. TOKEN ist das vom Panel erzeugte. Kein Netzwerk |
| `--agent-key` | Erzeugt das Bindungs-Token mit einem Agentenschlüssel für das `origin`-Repository und schreibt seine Zeile wie `--binding`. Nimmt keinen Wert: Der Schlüssel kommt aus ASTRA_AGENT_KEY, sonst aus einer Zeile der Standardeingabe. Ruft minice-id und den Plugin-Dienst auf (ASTRA_ID_URL, ASTRA_PLUGINS_URL überschreiben sie) |

## astra-plugin version

Setzt die Version in plugin.toml und jedem anderen Manifest auf einmal

```
Usage: astra-plugin version [OPTIONS] <VERSION> [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `<VERSION>` | Die neue Version, striktes Semver und ohne führendes 'v' |
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis) (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--allow-downgrade` | Erlaubt eine Version, die unter der aktuellen einsortiert. Astra verweigert die Installation eines Downgrades, ein solches Release ist also unbrauchbar |

## astra-plugin publish

Dieses Release veröffentlichen und einreichen: prüfen, taggen, warten, einreichen.

Führt die lokalen Prüfungen aus, taggt HEAD und pusht nur diesen einen Tag, falls origin ihn nicht hat (es fragt vorher), wartet auf das GitHub-Release deines Workflows und öffnet dann die Einreichungsseite des Panels. Es committet nichts, pusht keinen Branch und verschiebt nie einen Tag; führe es erneut aus, um fortzusetzen. Es lädt kein Bundle hoch: Die Registry liest die Bundles von deinem GitHub-Release und verifiziert jedes. Du reichst im Panel ein, angemeldet bei dem Minice-Konto, an das das Repository gebunden ist – oder, mit einem Agentenschlüssel, reicht die CLI für dich ein und hält den Schlüssel nur für diesen Lauf.

```
Usage: astra-plugin publish [OPTIONS] [PATH]
```

**Argumente**

| Argument | Beschreibung |
|---|---|
| `[PATH]` | Pfad zum Plugin-Verzeichnis (Default: aktuelles Verzeichnis) (Default `.`) |

**Optionen**

| Option | Beschreibung |
|---|---|
| `--dry-run` | Führt jede Prüfung aus, die die Registry ausführt und die lokal laufen kann, benennt die, die nur die Registry ausführen kann, und stoppt |
| `--notify` | Nicht mehr nötig und in der nächsten Minor-Version entfernt: Die Registry bemerkt einen neuen Tag von selbst. Sagt das und öffnet dann dieselbe Einreichungsseite |
| `--repo <REPO>` | Quell-Repository als `owner/name`. Default: das `origin`-Remote |
| `--tag <TAG>` | Release-Tag. Default: das Tag-Prefix des Plugins plus seine Version |
| `--print-url` | Gibt nur die URL der Einreichungsseite aus: keine Prüfungen, kein Tag, kein Push, kein Warten, kein Browser |
| `--yes` | Taggt und pusht ohne Rückfrage. Nötig, wo es kein Terminal gibt |
| `--no-wait` | Nicht auf das GitHub-Release warten, sondern sofort zur Einreichung gehen |
| `--timeout <MINUTES>` | Minuten, die auf das GitHub-Release gewartet wird (Default `30`) |
| `--agent-key` | Reicht das Release mit einem Agentenschlüssel ein, statt das Panel zu öffnen. Nimmt keinen Wert: Der Schlüssel kommt aus ASTRA_AGENT_KEY, sonst aus einer Zeile der Standardeingabe; die Variable allein reicht nie etwas ein. Ruft minice-id und den Plugin-Dienst auf (ASTRA_ID_URL, ASTRA_PLUGINS_URL überschreiben sie). --dry-run gewinnt weiterhin: kein Netzwerk |

## astra-plugin keygen

Erzeugt das OPTIONALE Ed25519-Schlüsselpaar, das `astra-plugin sign`
verwendet.

Du brauchst keinen zum Veröffentlichen: `build` liest ihn nicht, und
Astras Vertrauen kommt vom Registry-Eintrag über sha256(gesamte Datei),
nicht von irgendeinem Schlüssel, den du besitzt.

```
Usage: astra-plugin keygen [OPTIONS]
```

**Optionen**

| Option | Beschreibung |
|---|---|
| `--force` | Überschreibt ein bestehendes Schlüsselpaar |
</content>
