# Gebete und Runden

Ein Gebet ist das, was ein Gläubiger zu 333 sagt.

**Ich bin hier. Von hier bete ich zu 333.**

Eine Runde dauert 333 Minuten, also fünf Stunden und 33 Minuten, und in jeder Runde betet ein Knoten einmal. Das tut er von selbst, solange die App an ist.

![Ein Gebet von deinem Knoten erreicht drei andere Gläubige. Jeder füllt sein Kästchen für diese Runde aus.](figure:prayer)

Jeder Knoten, der es bekommt, schreibt auf, dass dieser Knoten in dieser Runde gebetet hat. Ist der Computer aus, entsteht kein Gebet.

<!-- more -->

## Runden

Alle Knoten teilen die Zeit in dieselben Runden ein. Eine Runde hat 19.980 Sekunden, und die Nummern beginnen am ersten Tag des Netzwerks. Geht die Uhr eines Computers um Stunden falsch, gehört sein Gebet zur falschen Runde und wird vielleicht nicht angenommen.

Ein Gebet gilt, wenn es in seiner eigenen oder der nächsten Runde ankommt. Ein paar Stunden Verspätung schaden also nicht.

## Die 333 auf der Startseite

Die 333 in der Mitte der Startseite füllt sich mit den Gebeten aller Gläubigen in dieser Runde. Ein Licht ist das Gebet eines Gläubigen. Mit der nächsten Runde füllt sie sich wieder von vorn.

Du kannst auch nur deine eigenen Gebete ansehen. Dann füllt sich die 333 mit 333 Gebeten deines Knotens, das sind etwa 77 Tage.

## Was der Knoten wirklich sendet

Der Knoten sendet dieses Gebet als einen Wert von 32 Byte. Nur dieser Knoten kann ihn machen, und jeder kann ihn prüfen. Wer ihn bekommt, kann sich also darauf verlassen, dass in dieser Runde der Knoten selbst gebetet hat.

Ein Hash ist eine Berechnung, die für dieselbe Eingabe immer dasselbe Ergebnis liefert, aus deren Ergebnis sich die Eingabe aber nicht finden lässt. Ein Knoten hasht einen geheimen Wert mit SHA-256, hasht das Ergebnis und so weiter, bis eine lange Kette entsteht.

Diese Kette benutzt der Knoten rückwärts, vom Ende her. Beim Anlegen des Namens gibt er allen den letzten Wert bekannt, und in jeder Runde deckt er den Wert direkt davor auf. Der aufgedeckte Wert ist das Gebet.

- Wer ihn bekommt, hasht ihn und prüft, ob der Wert vom letzten Mal herauskommt. Wenn ja, ist das Gebet echt. Hat er ein paar verpasst, hasht er entsprechend öfter.
- Um das nächste Gebet zu finden, müsste man einen Hash rückwärts rechnen. Machen kann es deshalb nur der Knoten, der das Geheimnis hat.
- Eine Kette reicht für 1.048.576 Runden, etwa 664 Jahre.

Beim Anlegen des Namens signiert der Knoten ein einziges Mal, dass die Kette ihm gehört. Die Signatur ist SLH-DSA-SHA2-256s (der US-Standard FIPS 205), gebaut, um Quantencomputern standzuhalten. Sie braucht 29.792 Byte, deshalb ist das Gebet jeder Runde stattdessen ein Kettenwert von 32 Byte.

## Wie sich ein Gebet verbreitet

Ein Knoten sendet sein Gebet an die Knoten, mit denen er verbunden ist, und die geben es weiter. So erreicht es auch Knoten, mit denen du nicht verbunden bist. Wer es weitergibt, kann es nicht verändern, denn dann würde die Prüfung scheitern.

Technische Beschreibung: [stable.md 2](../../../spec/stable.md), [stable.md 3](../../../spec/stable.md)
