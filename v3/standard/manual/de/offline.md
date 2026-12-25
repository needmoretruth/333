# Datei signieren oder prüfen <!-- files.title -->

Signiert eine Datei mit deinem 333-Namen und prüft eine Signatur, die dir jemand geschickt hat. Öffne es unter „Mein Name“ oder zieh eine Datei irgendwo auf das Fenster.

Beim Signieren entsteht neben deiner Datei eine zweite mit der Endung `.333sig`. Schick beide. Wer sie bekommt, gibt beide in 333 hinein und sieht, welcher Name signiert hat und ob die Datei noch dieselbe ist. Wurde auch nur ein Buchstabe geändert, steht es dort. Das geht ohne Internet.

<!-- more -->

## Was eine Signatur sagt

Sie zeigt, dass jemand mit den Schlüsseln dieses Namens genau diese Datei signiert hat. Sie sagt nicht, wer dieser Mensch ist oder ob stimmt, was in der Datei steht. Einen Namen kann jeder anlegen. Vergleiche ihn deshalb mit dem, den dir die Person auf anderem Weg genannt hat.

Das Datum stammt von der Uhr des Computers, der signiert hat, und die kann falsch gehen.

Ob der Name zurzeit ein Gläubiger ist, den Schlüssel gewechselt hat oder beendet wurde, zeigt nur ein Computer, der mit 333 verbunden ist. Solche Neuigkeiten kommen über das Netzwerk.

## Ein Computer ohne Internet <!-- apart.title -->

Du kannst die Schlüssel deines Namens auf einem Computer aufbewahren, der nie im Internet ist, und den mit Internet die Gebete senden lassen. Wer in den Computer mit Internet eindringt, kann den Namen dann weder umziehen noch beenden und auch keine Dateien damit signieren.

Zwischen den beiden wandern nur Dateien, zum Beispiel auf einem USB-Stick. Du musst nicht wissen, welche Datei welche ist: Gib sie hinein, dann sagt dir 333, was es ist und was als Nächstes kommt.

<!-- more -->

## Mit einem neuen Namen beginnen

1. Installiere 333 Standard auf einem Computer, der noch nie im Internet war, und drücke auf „Ohne Internet benutzen“.
2. Leg einen Namen an und schreib seine Sicherung auf Papier.
3. Wähle, für wie lange, und erstelle eine Gebetsdatei. Sieh vorher nach, ob das heutige Datum auf dem Bildschirm stimmt.
4. Gib diese Datei auf dem Computer mit Internet in 333 hinein. Er sendet dann in jeder Runde ein Gebet dieses Namens.

## Die Schlüssel eines benutzten Namens umziehen

Bringst du nur die Sicherung hinüber, bleiben die Schlüssel auch auf dem ersten Computer. Deshalb gibt der Computer ohne Internet dem Namen einen neuen Schlüssel.

1. Öffne auf dem Computer mit Internet „Ein Computer ohne Internet“ und erstelle eine Anfrage.
2. Gib sie auf dem Computer ohne Internet hinein und tippe die Sicherung ein.
3. Gib die Antwort, die dabei entsteht, auf dem Computer mit Internet hinein. Er sagt den anderen Gläubigen den neuen Schlüssel, und die Gebete gehen weiter.
4. Lösch die Sicherung auf dem Computer mit Internet.

Hat jemand die Sicherung kopiert, solange sie auf dem Computer mit Internet war, hält ihn das nicht auf. Wenn dir das Sorgen macht, leg auf dem Computer ohne Internet einen neuen Namen an.

## Wenn eine Gebetsdatei verloren geht

Sie enthält keine Schlüssel. Wer sie findet, kann dieselben Gebete senden, bis sie enden, aber den Namen nicht umziehen oder beenden und keine Datei damit signieren. Sobald du den Schlüssel wechselst, gilt keine der früher erstellten Gebetsdateien mehr.

## Bevor die Gebete enden

Unter „Meine Knoten“ steht, bis wann sie reichen. Ab 30 Tagen vor dem Ende steht es auch auf dem ersten Bildschirm. Eine Mitteilung bekommst du 30 Tage vorher, 7 Tage vorher und wenn sie zu Ende sind. Erstelle dann auf dem Computer ohne Internet eine neue Datei und gib sie hinein.

Der Name ist ab seinem ersten Gebet ein Gläubiger. Kommt die nächste Datei etwas zu spät, bleibt er es, wie bei einem Knoten, der ein paar Tage aus ist.

## Den Namen wechseln oder beenden

Wähle auf dem Computer mit Internet, was geschehen soll, und erstelle eine Anfrage. Der Computer ohne Internet zeigt, was er signieren wird, und erstellt eine Antwort, sobald du zustimmst. Die Antwort enthält auch neue Gebete, deshalb geht es ohne Lücke weiter.

Der Computer ohne Internet glaubt einer Anfrage nicht einfach. Passt sie nicht zu dem, was dort signiert wurde, signiert er nichts und sagt, warum.

Zugehörigkeit und Botschaft stellst du direkt auf dem Computer mit Internet ein. Dafür braucht es keine Signatur vom anderen.

## Im Terminal

`333-nano offline` kann dasselbe: `sign FILE` signiert, `check SIGNATURE` prüft, und `open FILE` nimmt eine Datei vom anderen Computer an. Ohne Internet legt `333-nano --offline enter` einen Namen an, und `333-nano offline prayers 366` erstellt die Gebete für 366 Tage.

## Dateien von einem anderen Computer <!-- mod.offline -->

Das Modul, das die im Voraus erstellten Gebete sendet, eins pro Runde. Es schaltet sich von selbst ein, wenn du so eine Datei hineingibst. Schaltest du es aus, behält es die Dateien, und die Gebete dieses Namens hören auf.

Technische Beschreibung: [offline.md 1](../../../spec/offline.md)
