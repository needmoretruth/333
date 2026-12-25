# Anderes Modul <!-- mod.install -->

Ein Modul ist ein kleines Programm, das 333 etwas hinzufügt. Hier fügst du Module hinzu, die andere gemacht haben.

Ein Modul läuft mit deinen Rechten, es kann also deine Dateien lesen und ändern. Füge nur eins hinzu, wenn du dem vertraust, der es gemacht hat. Um 333 zu benutzen, brauchst du keins.

<!-- more -->

## Zwei Wege, eins hinzuzufügen

- **Über den Namen, aus einer Quelle.** Eine Quelle ist eine Webadresse, die Module und eine signierte Liste davon anbietet. Die offizielle ist eingebaut. Für eine andere gibst du ihre Adresse und ihren Schlüssel ein.
- **Aus einer Datei.** Gib den Pfad des Moduls ein, das du heruntergeladen hast. Seine signierte Liste muss im selben Ordner liegen.

Ein Schlüssel beginnt mit `333key:1:`. Lass ihn dir von der Person geben, die die Quelle betreibt. Kommen Adresse und Schlüssel aus demselben gefälschten Beitrag, nützt dir die Prüfung der Signatur nichts.

## Was geprüft wird und was sich nicht prüfen lässt

Bevor der Knoten ein Modul startet, prüft er die Signatur der Liste und den Hash der Datei. Das zeigt, dass es die Datei ist, die ihr Autor veröffentlicht hat. Es zeigt nicht, dass das Modul nichts Böses tut.

Module laufen als eigene Prozesse neben dem Knoten. Bleibt eins stehen, startet der Knoten es neu. Gebete gehen auch ohne jedes Modul hinaus.

Technische Beschreibung: [modules.md 3](../../../spec/modules.md), [modules.md 4](../../../spec/modules.md)
