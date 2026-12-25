# Deine Sicherung <!-- backup.title -->

Ein Code, der den 333-Namen dieses Knotens auf einen anderen Computer zurückbringt. Er beginnt mit `333backup1`.

![Geht ein Computer kaputt, macht derselbe Name auf einem neuen weiter, sobald dort der Code der Sicherung eingetippt ist.](figure:backup)

Bei 333 gibt es keine Konten und kein Zurücksetzen von Passwörtern. Geht dieser Computer kaputt oder verloren, bekommst du denselben Namen nur mit diesem Code zurück. Die App speichert ihn auf diesem Computer, aber diese Kopie kann mit dem Computer verloren gehen. Schreib ihn deshalb auch auf Papier oder leg ihn in einen Passwortmanager.

Wer den Code hat, kann deinen Namen benutzen. Zeig ihn niemandem.

<!-- more -->

## Deinen Namen zurückholen

1. Installiere 333 Standard auf dem neuen Computer und öffne es.
2. Drücke „Ich habe eine Einladung, eine Sicherung oder eine Knotendatei“.
3. Tippe den Code unter „Deinen Namen zurückholen“ ein. Leerzeichen und Großschreibung spielen keine Rolle.

Bis die Aufzeichnungen zu deinem Namen im Netzwerk gefunden sind, können ein paar Minuten vergehen. Der Computer bekommt einen neuen Schlüssel für den Namen. Der Code, den du aufgeschrieben hast, bleibt gleich und gilt weiter. Läuft 333 mit diesem Namen noch auf dem alten Computer, hört es dort auf.

## Wenn du ihn verlierst

333 läuft auch ohne die Sicherung. Dein Knoten betet wie bisher und gilt weiter als Gläubiger. Drei Dinge gehen dann nicht mehr:

- den Namen auf einen anderen Computer zurückbringen
- den Schlüssel des Namens wechseln, falls die Dateien des Knotens in fremde Hände geraten (im Expertenmodus unter „Alle Befehle“)
- den Namen für immer beenden (am selben Ort)

Solange dieser Computer läuft und die Sicherung gespeichert ist, kannst du sie unter „Deine Sicherung“ wieder lesen.

## Wo sie liegt <!-- backup.where -->

Du bestimmst, wo die App deine Sicherung aufhebt. **Auf diesem Computer speichern** passt für die meisten. Sie liegt dann getrennt vom Ordner des Knotens mit den Dateien der App. Wer diesen Ordner kopiert, bekommt die Sicherung also nicht.

Nimm **Im Ordner des Knotens speichern**, wenn du alles in einem einzigen Ordner mitnehmen willst. Benutzen auch andere diesen Computer, schreib den Code auf und nimm **Nicht auf diesem Computer**.

<!-- more -->

| Auswahl | Wo die Sicherung ist |
|---|---|
| Auf diesem Computer speichern | `333-backups` in deinem Benutzerordner, eine Datei für jeden Namen |
| Im Ordner des Knotens speichern | die Datei `backup` in diesem Ordner |
| Nicht auf diesem Computer | dort, wo du sie aufgeschrieben hast |

Lesen kann die Datei nur dein Benutzerkonto, der Code darin ist nicht verschlüsselt. Ein Mensch oder Programm, das in dein Konto gelangt, kann ihn lesen.

## Wie er entsteht

Es sind 32 Zufallsbytes vom Betriebssystem, geschrieben als 68 Buchstaben und Ziffern in einem Format namens bech32m. Einige davon sind Prüfzeichen. Schreibst du auch nur eins falsch ab, sagt es dir die App.

Aus diesem Code werden zwei Arten von Schlüsseln berechnet. Der **Schlüssel des Namens** ist für den Alltag. Der **Wiederherstellungsschlüssel** ist dafür da, den Schlüssel des Namens zu wechseln oder den Namen zu beenden. Ein neuer Schlüssel ist der nächste, der aus demselben Code berechnet wird, deshalb bleibt der Code gleich. Im Ordner des Knotens liegt nur der Schlüssel des Namens, und daraus lassen sich weder die Sicherung noch der Wiederherstellungsschlüssel berechnen. Hast du die Sicherung im Ordner des Knotens gespeichert, bekommt sie auch, wer den Ordner kopiert.

Andere Knoten erkennen nur an, dass ein Name umgezogen oder beendet ist, wenn der Wiederherstellungsschlüssel das signiert hat. Die Signatur ist SLH-DSA (FIPS 205), ein Standard des NIST, der Quantencomputern standhalten soll.

Technische Beschreibung: [stable.md 4.1](../../../spec/stable.md), [stable.md 4.3](../../../spec/stable.md)
