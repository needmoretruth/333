# Aktualisierungen

Ist eine neue Version da, steht sie unten im Fenster, zusammen mit dem, was besser geworden ist. Drücke „Aktualisieren“, dann lädt 333 sie herunter, installiert sie und öffnet sich als neue Version wieder. Dein Name und deine Einstellungen bleiben, wie sie sind. Du kannst auch jederzeit selbst nachsehen, bei der Version in den „Einstellungen“.

<!-- more -->

Linux fragt vor dem Installieren nach dem Passwort deines Computers. Ein Mac fragt, wenn der Ordner der App nicht dir gehört, Windows fragt nicht. Das Passwortfenster gehört zu deinem System, und 333 sieht nicht, was du dort eintippst.

Bricht das Herunterladen ab, geht es beim nächsten Mal dort weiter. Geht der Computer mitten im Installieren aus, ist dein Name noch da: Starte ihn neu und drücke noch einmal „Aktualisieren“, um fertig zu werden. Läuft die neue Version nicht, bekommst du die bisherige zurück.

Die App installiert nur, was needmoretruth signiert hat. Sie prüft alle drei Signaturen der Liste (SLH-DSA-SHA2-256s, SLH-DSA-SHAKE-256s und LMS mit BLAKE2s) mit den öffentlichen Schlüsseln, die sie mitbringt, und vergleicht Größe und Hashes des Downloads mit der Liste. Das Programm, das installiert, prüft alles noch einmal von vorn und installiert genau die Datei, die es geprüft hat. Eine Version, die niedriger ist als deine, und eine alte Liste weist es ab.

Technische Beschreibung: [modules.md 8](../../../spec/modules.md)

## Automatisch prüfen <!-- update.by_itself -->

Sieht beim Start von 333 und alle 333 Minuten nach einer neuen Version. Ist das Fenster zu, zeigt dein Computer für jede Version eine Mitteilung. Das ist von Anfang an eingeschaltet.

Schaltest du es aus, fragt 333 von selbst niemanden, und du erfährst nichts von neuen Versionen. „Jetzt prüfen“ geht weiterhin jederzeit.

Plugins haben einen eigenen Schalter auf der Seite [Plugins](plugins.md).

<!-- more -->

Die Liste neuer Versionen wird geholt, solange dein Knoten läuft, auch wenn das Fenster zu ist. Wie oft, stellst du im Expertenmodus unter „Alle Befehle“ beim Modul „Hinweis auf neue Versionen“ in Minuten ein. Bist du über Tor oder ein VPN verbunden, laufen das Nachsehen und das Herunterladen auch darüber. Solange dein Tor oder VPN aus ist, fragt es nach nichts.

## Automatisch installieren <!-- update.auto -->

Ist das an, wird eine neue Version installiert, sobald das Fenster zu ist, und der Knoten startet neu. Eine Mitteilung sagt es dir danach.

Du musst dann nie etwas drücken, aber die App ändert sich auch an dem Tag, an dem eine Version herauskommt. Willst du erst sehen, was sich geändert hat, lass es aus.

<!-- more -->

Unter Linux fragt das Einschalten einmal nach deinem Passwort. Danach braucht das Installieren neuerer Versionen, die needmoretruth signiert hat, keins mehr. Schaltest du es aus oder entfernst die App, ist diese Erlaubnis wieder weg.

Ließ sich eine Version so nicht installieren, sagt es dir eine Mitteilung, und von selbst wird sie nicht noch einmal versucht.

## Vorige Version <!-- update.back -->

Gefällt dir die neue Version nicht, drücke „Zurück“. Du bekommst die, die du vor der Aktualisierung hattest. Dein Name, deine Einstellungen und deine Sicherung bleiben, wie sie sind.

<!-- more -->

Die App hebt die Installationsdatei der vorigen Version auf und prüft ihre Signaturen noch einmal, wenn du zurückgehst. Die Version, von der du zurückgegangen bist, wird dir nicht wieder angeboten, die nächste schon.
