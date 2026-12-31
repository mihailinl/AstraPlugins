> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../en/publishing.md) maßgeblich.

# Ein Plugin veröffentlichen

**Der ganze Weg, von einem leeren Verzeichnis bis zu einem Plugin, das Nutzer
installieren können.** Geschrieben für einen Menschen oder seinen KI-Agenten:
Führe die Befehle der Reihe nach aus.

Ein Release ist ein Tag in deinem öffentlichen GitHub-Repository, an dessen
GitHub-Release die gebauten `.astraplugin`-Dateien hängen. Die Registry liest
diese Dateien und nichts anderes: Quellcode zu pushen oder jemandem ein Bundle
zu schicken veröffentlicht nichts. Außerdem brauchst du ein Minice-Konto.

## 1 · Die CLI installieren

Linux x64 oder macOS arm64:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```bash
curl -fsSL https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.sh | sh
```

Windows x64, in PowerShell:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```powershell
irm https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.ps1 | iex
```

Andere Plattformen und Bauen aus dem Quellcode: [Die CLI
installieren](install-cli.md).

Ab 0.6.0 legt `publish` den Tag selbst an. Wenn
`astra-plugin publish --help` kein `--yes` auflistet, ist dein Release älter:
Pushe den Tag selbst (`git tag v0.1.0 && git push origin v0.1.0`), warte auf das
GitHub-Release und führe dann `publish` aus.

## 2 · Das Plugin und seinen Release-Workflow anlegen

<!-- doctest: cli -->
```bash
astra-plugin new dice-roller
cd dice-roller
astra-plugin test .
astra-plugin init-ci
```

Setze vorher `author`, `description` (auf Englisch) und `license` in
`plugin.toml`. Alle drei landen auf deiner Store-Karte, und die Lizenz muss auf
der Open-Source-Allowlist der Registry stehen.

**Wenn dein Plugin etwas verkauft,** zum Beispiel ein Abo, sag es in der
`description` oder am Anfang der README, und lass das Angebot in der
Steam-Version von Astra weg: [woran ein Plugin sie erkennt](3-reference/environment.md#wo-das-plugin-läuft).

`init-ci` schreibt `.github/workflows/release.yml`, einen Workflow, den du frei
bearbeiten kannst: Bei einem Versions-Tag baut er die Bundles und erstellt das
GitHub-Release. **Jede andere CI oder ein Release von Hand funktioniert genauso
gut**, solange jedes Asset `<id>-<version>-<target>.astraplugin` heißt – so
nennt `astra-plugin build` die Dateien. `init-ci --reusable` schreibt
stattdessen einen kurzen Aufruf von Astras gemeinsamem Workflow.

Eine Build-Attestierung ist optional. Der Workflow fügt eine hinzu, und das
Listing zeigt sie als Abzeichen; ein Release ohne sie wird trotzdem
veröffentlicht.

In einem Repository mit mehreren Plugins führst du `init-ci` im Verzeichnis
jedes Plugins aus. Jedes bekommt ein eigenes Tag-Präfix, `<id>-v`.

## Das Repository binden

Ein Listing gehört zu einem Minice-Konto, und eine Zeile in deinem Repository
sagt, zu welchem. Pushe das Repository öffentlich nach GitHub. Melde dich dann
unter https://astra.minice.ai/plugins mit dem Konto an, das veröffentlichen
wird, erzeuge ein Binding-Token für das Repository und führe aus:

<!-- doctest: cli -->
```bash
astra-plugin init-ci --binding <token>
git add .well-known .github && git commit -m "Bind and add the release workflow" && git push
```

Das Token wird als erste Zeile von `.well-known/astra-plugin-owner` im
Stammverzeichnis des Repositorys geschrieben und muss in dem Commit sein, den du
taggst. Es ist öffentlich und authentifiziert kein Release, also **merge nie
eine Binding-Zeile, die du nicht selbst erzeugt hast**. Ein erzeugtes Token läuft
30 Tage nach seiner Erzeugung ab, außer eine laufende Einreichung nennt es oder
seine Zeile steht beim Anwenden der Regel im Standardbranch des Repositorys; wer
die Zeile nicht im Standardbranch hat, erzeugt ein neues.

Das Repository umzubenennen oder zu übertragen lässt installierte Kopien
zurück: Sie erhalten keine Updates mehr, bis sie neu installiert werden.

## 3 · Veröffentlichen

<!-- doctest: cli -->
```bash
astra-plugin publish
```

Ein Befehl, in dieser Reihenfolge:

1. führt jede Prüfung aus, die lokal laufen kann (`--dry-run` führt nur diese
   aus);
2. wenn `origin` für diese Version keinen Tag hat, fragt er nach, taggt dann
   `HEAD` und pusht genau diesen Tag. Der Arbeitsbaum muss sauber und `HEAD`
   nach `origin` gepusht sein;
3. wartet auf das GitHub-Release und seine Bundles (`--timeout <Minuten>` oder
   `--no-wait`);
4. öffnet die Einreichungsseite des Panels, zum Beispiel
   https://astra.minice.ai/plugins/_/submit?repo=you/dice-roller&tag=v0.1.0.

**Einreichen** drückst du dort selbst, angemeldet bei dem Konto, an das das
Repository gebunden ist.

Er committet nie, pusht nie einen Branch und verschiebt nie einen Tag. Führe ihn
erneut aus, um fortzusetzen. Ohne Terminal ändert er nichts, außer du übergibst
`--yes`. `--print-url` gibt nur den Link aus. `astra-plugin check --tag v0.1.0`
liest die Binding-Zeile aus dem Tag, so wie es die Registry tun wird.

**Jedes Release nach dem ersten:**

<!-- doctest: cli -->
```bash
astra-plugin version 0.2.0
git commit -am "release 0.2.0" && git push
astra-plugin publish
```

Ein gelistetes Plugin braucht keine Einreichung: Die Registry findet den neuen
Tag innerhalb von etwa einer halben Stunde, du kannst die Seite also schließen.

## Was danach passiert

Ein Release, das alle automatischen Prüfungen besteht, wird **sofort
veröffentlicht**, auch ein erstes Listing, und als *nicht von Astra-Moderatoren
geprüft* markiert. Ab dem Astra-Release, das die Markierung zeigt, sehen Nutzer
eine Warnung, bis ein Moderator diese Version prüft. Geprüft heißt, dass ein
Moderator sie gelesen hat, mehr nicht.

Drei Dinge warten auf einen Moderator: ein Release aus einem anderen Repository
oder Konto als dem des Listings, eine Binding-Zeile mit einem anderen Token und
ein Plugin, das `dom_access` verlangt.

Probleme in Übersetzungen oder Kartentexten, die Marke eines Dritten im Namen
und ein Bundle für eine nicht unterstützte Plattform sind Warnungen, und das
Release wird trotzdem veröffentlicht.

Das Panel zeigt den Zustand, und Benachrichtigungen gehen an die E-Mail deines
Minice-Kontos:

| Zustand | Bedeutet |
|---|---|
| `received` | Angenommen, noch nicht gelesen |
| `checking` | Der Bot prüft das Release |
| `held` | Ein Moderator muss entscheiden |
| `approved` | Ein Moderator hat zugestimmt; als Nächstes wird veröffentlicht |
| `delayed` | Wird zum angezeigten Zeitpunkt veröffentlicht. Nichts Neues wartet hier |
| `published` | In die Registry committet |
| `served` | Im signierten Katalog, aus dem Astra installiert |
| `refused` | Eine Prüfung ist fehlgeschlagen; das Panel nennt den Code |
| `stopped` | Du hast es vor der Veröffentlichung gestoppt |

Stoppen, Zurückziehen (Yank), Einspruch und Meldung gibt es ebenfalls im Panel.
Ein Yank lässt sich nicht rückgängig machen.

## Wenn es abgelehnt wird

Von `publish` selbst:

| Meldung | Abhilfe |
|---|---|
| no workflow in .github/workflows starts on the tag | `astra-plugin init-ci`, committen, pushen |
| uncommitted changes, or HEAD is not pushed | Committen und `git push` |
| the tag already exists at another commit | `astra-plugin version <next>`, committen, pushen |
| there is no terminal to ask on | `--yes` ergänzen |
| the workflow failed | War es ein Aussetzer, auf GitHub neu starten; sonst beheben und die Version erhöhen |
| no release after the timeout | Im Actions-Tab nachsehen, dann `publish` erneut ausführen |

Von der Registry, im Panel mit einem Code angezeigt. **Recheck** liest denselben
Tag erneut, für eine Korrektur außerhalb davon, etwa ein fehlendes Asset. Eine
Korrektur an etwas im getaggten Commit oder seinen Bundles braucht eine neue
Version.

| Code | Abhilfe |
|---|---|
| `B_UNBOUND` | Keine Binding-Zeile im getaggten Commit: [binden](#das-repository-binden), neue Version taggen |
| `B_BINDING_MALFORMED` | `init-ci --binding <token>` schreibt die Zeile neu; neue Version |
| `B_BINDING_UNUSABLE` | Neues Token für dieses Repository erzeugen; neue Version |
| `B_BINDING_INVALID` | Das Token ist unbekannt, widerrufen, abgelaufen oder für ein anderes Repository: ein neues erzeugen |
| `B_ACCOUNT_INELIGIBLE` | Das Konto darf nicht veröffentlichen; beheben, dann Recheck |
| `B_OWNER_CHANGED` | Das Repository hat den Besitzer gewechselt; ein Moderator entscheidet |
| `B_REPOSITORY_RECYCLED` | Der Name zeigt jetzt auf ein anderes Repository; nur ein Moderator kann das Listing zurücksetzen |
| `E_RELEASE_NOT_FOUND` | Den Release-Entwurf veröffentlichen, das Repository öffentlich machen, Recheck |
| `E_NO_BUNDLE_ASSETS` | Die `.astraplugin`-Dateien anhängen, Recheck |
| `E_ASSET_FILENAME` | Die Assets so benennen wie `astra-plugin build`; neue Version |
| `E_VERSION_NOT_NEW` | Die Version erhöhen |
| `E_LICENSE_NOT_ALLOWED` | Eine Lizenz aus der Allowlist verwenden; neue Version |
| `E_METADATA_MISSING` | `description` und `author` ausfüllen; neue Version |
| `E_ID_RESERVED` / `E_TYPOSQUAT_COLLISION` | Eine andere id wählen |
| `E_HOST_RPC_UNDECLARED` | Die Capability deklarieren, die der Aufruf braucht; neue Version |
| `E_ATTESTATION_INVALID` | Eine angehängte Attestierung ist ungültig: in der CI neu bauen, neue Version |

Alle Codes stehen in
[BOT-CHECKS.md](https://github.com/mihailinl/astra-registry/blob/main/docs/BOT-CHECKS.md)
der Registry, die Regeln in ihrer
[POLICY.md](https://github.com/mihailinl/astra-registry/blob/main/docs/POLICY.md).

## Einem Agenten Zugang geben

Mit einem **Agentenschlüssel** kann ein Agent auch die beiden Panel-Schritte
erledigen: das Binding erzeugen und einreichen. Erstelle den Schlüssel in der
Schlüsselliste der Minice-Website, angemeldet bei dem Konto, dem das Listing
gehört, und wähle seine Repositorys: Eine Liste ist sicherer als ein ganzer
GitHub-Owner, bei dem jeder Schreibberechtigte dort unter deinem Namen
veröffentlichen kann. Gib ihn dem Agenten in der Umgebung als
`ASTRA_AGENT_KEY`:

<!-- doctest: cli -->
```bash
astra-plugin init-ci --agent-key
astra-plugin publish --agent-key --yes
```

Committe und pushe die Binding-Zeile zwischen den beiden Befehlen. Nur
`--agent-key` benutzt den Schlüssel; `--dry-run` nie. Er kann nichts anderes:
kein Yank, kein Stoppen, kein Einspruch, kein Lesen.

Die CLI liest den Schlüssel aus der Variable oder aus einer Zeile der
Standardeingabe, behält ihn für einen Lauf und schreibt ihn nirgendwohin.
**Committe ihn nie und setze ihn nie auf eine Befehlszeile.** Widerrufe einen
geleakten Schlüssel in der Schlüsselliste; das zieht auch zurück, was er
eingereicht hat, und die ungenutzten Token, die er erzeugt hat. `not_owner`
bedeutet, dass der Geltungsbereich des Schlüssels das Repository nicht umfasst,
`429` bedeutet: eine Minute warten.

## Was Vertrauen begründet

Die Registry gegenzeichnet den SHA-256 jeder Datei, und Astra installiert, was
dazu passt. Ein Schlüssel von dir ist nicht beteiligt: `astra-plugin keygen` und
`sign` sind zum Veröffentlichen nicht nötig. **Nichts davon sagt, dass der Code
sicher ist.** Ein Plugin ist ein natives Programm mit den vollen Rechten des
Nutzers. Siehe [das Sicherheitsmodell](1-orientation/security.md).

## Siehe auch

- [Ein Quellverzeichnis sideloaden](5-publish/sideload.md), die Schleife beim Entwickeln
- [Eine lokale `.astraplugin`-Datei installieren](5-publish/local-install.md)
- [`spec/bundle-v2.md`](spec/bundle-v2.md), das Bundle-Format
