> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../../en/5-publish/get-listed.md) maßgeblich.

# Gelistet werden

Diese Seite ist jetzt Teil von [Ein Plugin veröffentlichen](../publishing.md).

## Wie dein Listing aussehen wird

Zwei Dateien entscheiden das, und beide hast du bereits neben
`plugin.toml`. Keine wird irgendwo im Manifest benannt — der Packer greift
sie anhand ihres Namens auf, und die Registry liest sie aus dem Bundle,
das sie gerade verifiziert hat, zurück aus. Du tippst nie eine URL, und
niemand kann eine für dich eintippen.

**Das Icon** — das Bild auf der Karte deines Plugins. Eines von:

<!-- doctest: illustrative reason="the accepted filenames, not a command; spec/icon-formats.yaml is the list both the packer and the registry read" -->
```
icon.png    icon.webp    icon.svg    icon.jpg    icon.ico
```

`astra-plugin new` scaffoldet ein Platzhalter-`icon.svg`, damit es etwas
zum Ersetzen gibt. Zeichne es quadratisch; es wird bei etwa 64 Pixeln
angezeigt, will also eine kräftige Silhouette statt feiner Details, und
sollte sowohl auf hellem als auch dunklem Hintergrund lesbar sein, weil
der Store dem Theme des Nutzers folgt. PNG mit transparentem Hintergrund
ist die übliche Antwort.

Wenn du ein SVG ausliefertst, halte es statisch: kein `<script>`, keine
`on*`-Handler, kein `<foreignObject>`, und keine Referenz auf irgendetwas
außerhalb deiner Maschine. Ein Icon, das eines davon trägt, wird
verworfen, und dein Plugin listet ohne Bild. Das lässt dein Release nicht
scheitern — eine dekorative Datei ist kein Gate fürs Ausliefern von
Software — aber du bekommst eine entsprechende Warnung, und niemand sieht
dein Icon.

**Halte es unter 8 KiB** (8.192 Bytes). Das Icon jedes Eintrags wird in einen
einzigen signierten Katalog eingebettet, den jede Astra-Installation vollständig
herunterlädt, also bezahlt jeder Nutzer jedes Plugins für ein großes Icon. Ein
größeres wird genauso verworfen — dein Release wird gelistet, mit einem
Buchstaben auf der Karte statt deines Bildes —, und `astra-plugin build` warnt
dich, bevor du taggst. Exportiere es in 128×128: als WebP mit Qualität 80 sind
das selbst bei detaillierter Grafik wenige Kilobyte, und ein flaches Design ist
als SVG meist noch kleiner.

**`README.md`** — die Seite deines Plugins, gezeigt, wenn jemand auf die
Karte klickt. Das ist, was eine Person liest, während sie entscheidet, ob
sie dich installiert, was es wertvoller macht als die einzeilige
Zusammenfassung.

Es wird als GitHub-flavored Markdown gerendert, Tabellen eingeschlossen.

**Astra zeigt kein README-Bild, nur seinen Alt-Text.** Wo ein Bild stünde,
gibt der Store den Text zwischen den eckigen Klammern aus. Dieser Text ist
alles, was ein Leser von deinem Screenshot erfährt, und ein Bild mit leerem
Alt-Text, `![](docs/editor.png)`, zeigt gar nichts. Schreib den Alt-Text als
den Satz, der gelesen werden soll, nicht als Dateinamen oder als das Wort
„Screenshot“:

<!-- doctest: illustrative reason="markdown an author writes in their own README; there is nothing here for a runner to execute" -->
```markdown
![The command editor, mid-roll](docs/editor.png)
![The trigger firing on a natural 20](docs/trigger.png)
```

Die Registry wendet drei Regeln an, wenn sie dein Listing ableitet. Die
ersten beiden entscheiden, was ein Astra-Release von vor dieser Änderung
anzeigt, denn solche Releases zeigen auf GitHub gehostete Bilder noch an:

- **Verlinke Bilder mit einem relativen Pfad** und committe sie in dein
  Repository. Sie werden so umgeschrieben, dass sie auf genau den Commit
  zeigen, aus dem dein Release gebaut wurde, sodass sich ein Bild nicht
  ändern kann, nachdem jemand das Listing genehmigt hat.
- **Bilder, die irgendwo außer bei GitHub gehostet sind, werden
  verworfen** und durch ihren Alt-Text ersetzt. Build-Badges
  eingeschlossen. Das ist eine Datenschutzregel und keine
  Sicherheitsregel: jedes entfernte Bild in einer gerenderten README ist
  eine Anfrage von der Maschine eines Nutzers, gestellt bevor er
  irgendetwas installiert hat.
- **Rohes HTML wird entfernt.** Verwende Markdown fürs Layout.

Lange READMEs werden bei 16 KB an einer Zeilengrenze abgeschnitten, mit
einem Link zum Rest auf GitHub.

## Das Repository binden

[Das Repository binden](../publishing.md#das-repository-binden).

## Einem Agenten Zugang geben

[Einem Agenten Zugang geben](../publishing.md#einem-agenten-zugang-geben).
