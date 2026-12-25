# Knoten

Der Knoten ist das Programm auf diesem Computer, das Gebete sendet und empfängt. Der Expertenmodus zeigt seine Arbeit in Zahlen und lässt dich daran drehen. Auch ohne jede Änderung tut er alles, was ein Gläubiger tut.

<!-- more -->

Änderst du eine Einstellung und drückst „Übernehmen und neu starten“, hält der Knoten kurz an und startet neu. Dein Name und die Aufzeichnung bleiben.

## Runde <!-- set.epoch -->

Die Nummer der jetzigen Runde. Eine Runde dauert 333 Minuten, und jeder Knoten hat dieselbe Nummer.

<!-- more -->

Gezählt wird ab dem ersten Tag des Netzwerks, dem 29. November 2026 (UTC). Weicht deine Nummer von der eines anderen Knotens ab, geht die Uhr eines der Computer falsch. Siehe [Gebete und Runden](prayer.md).

## Geprüfte Knoten <!-- set.watching -->

Bei wie vielen anderen Knoten dieser jede Runde prüft, ob ein Gebet kam. Die zweite Zahl ist das Höchste, was er prüft.

<!-- more -->

Hat das Netzwerk weniger Knoten als diese Grenze, prüft der Knoten alle, die er kennt. Darüber prüft er einen Teil und schätzt daraus die Zahl der Gläubigen.

## Verbindungen bisher <!-- set.connections -->

Wie viele Verbindungen es gab, seit der Knoten gestartet ist. Geschlossene sind mitgezählt, es ist also nicht die Zahl der gerade offenen.

<!-- more -->

Eine unverschlüsselte kam mit einem Knoten zustande, der die Verschlüsselung aus hat. Willst du solche nicht, kannst du unter [Verschlüsselung](encryption.md) einstellen, dass sich deiner nur mit Knoten verbindet, die verschlüsseln.

## Höchstzahl geprüfter Knoten (K) <!-- set.watch -->

So viele Knoten werden höchstens einzeln auf ihre Gebete geprüft. Am Anfang sind es 3.000. Gibt es mehr Gläubige, prüft der Knoten einen Teil und schätzt die Gesamtzahl.

Eine höhere Zahl macht die Angabe der Gläubigen genauer und braucht mehr Arbeitsspeicher und Datenverkehr. Gibt es weniger Gläubige als die Grenze, ändert eine höhere nichts. Bei 3.000 haben in einem großen Netzwerk schon etwa 3.000 Knoten jedes Gebet, das ist reichlich. Willst du mehr für das Netzwerk tun, [bewahre seine Geschichte](archive.md).

<!-- more -->

Möglich sind 100 bis 100.000. Welche Knoten geprüft werden, entscheiden Hashes. Dieser Knoten hat einen Platz, der aus seiner IP-Adresse berechnet ist, und prüft die Knoten, die diesem Platz am nächsten sind. Andere Knoten haben andere Plätze und prüfen andere Gläubige. Wer Namen macht, die in der Nähe landen, treibt die Schätzung nicht hoch: Jeder zählt nur als der eine Knoten, der er ist.

Technische Beschreibung: [sample.md 1](../../../spec/sample.md), [sample.md 2](../../../spec/sample.md)

## Nachbarn <!-- set.neighbours -->

Mit wie vielen Knoten dieser verbunden bleibt. Am Anfang sind es 8. Über sie verbreiten sich Gebete im ganzen Netzwerk.

Versuch mehr, wenn deine Verbindungen oft abbrechen. Weniger verbrauchen weniger Datenverkehr.

Acht sind auch für das Netzwerk reichlich. Bei 40 Knoten brachte ein Wechsel auf 16 die Gebete nicht schneller voran, und jeder Knoten sendete doppelt so viel. Willst du mehr für das Netzwerk tun, [bewahre seine Geschichte](archive.md).

<!-- more -->

Möglich sind 1 bis 64. Mit nur einem bist du abgeschnitten, sobald dieser Knoten geht oder Gebete zurückhält, bis ein anderer gefunden ist. Geht ein Nachbar, findet der Knoten einen anderen an seiner Stelle.

Technische Beschreibung: [entry.md 10](../../../spec/entry.md)

## Ältere Aufzeichnungen bewahren <!-- set.history -->

Wie viel von dem bleibt, was älter ist als die letzten 333 Runden, in Einheiten von 333 Runden. Diese App fängt mit 333 Einheiten an, das sind etwa 70 Jahre. 0 bewahrt nichts.

<!-- more -->

Bewahrt wird eine gekürzte Aufzeichnung der Gläubigen, die dieser Knoten geprüft hat. Computer, die die Geschichte bewahren, bekommen sie, wenn sie fragen. Selbst bei 3.000 Gläubigen sind es nur ein paar MB im Jahr.

Technische Beschreibung: [archive.md 1](../../../spec/archive.md)

## Eigene Adresse <!-- set.listen -->

IP-Adresse und Port, unter denen andere Knoten diesen Computer erreichen. Hinter einem Router zu Hause oder im Büro lass es leer, dann regelt der Knoten das selbst.

Trag etwas ein, wenn dies ein Server mit öffentlicher IP-Adresse ist.

<!-- more -->

Bleibt es leer, benutzt der Knoten Port 3333 und bittet den Router, ihn zu öffnen. In welcher Reihenfolge er das versucht, steht unter [Verbindung](connection.md). Mit Tor nimmt er Verbindungen an seiner Onion-Adresse an.

Technische Beschreibung: [entry.md 11](../../../spec/entry.md)
