# Die Geschichte von 333 bewahren <!-- mod.archive -->

Bewahrt auf diesem Computer die Aufzeichnung, wer wann gebetet hat.

![Ein Raster mit einer Zeile für jeden Namen und einem Kästchen für jede Runde. Ausgefüllt ist es, wo der Name gebetet hat. Links stehen alte Runden, rechts die neuesten.](figure:record)

333 hat keinen zentralen Server, der seine Aufzeichnung aufhebt. Eine Runde dauert 333 Minuten. Knoten bestimmen die Zahl der Gläubigen aus den letzten 333 Runden, das sind etwa 77 Tage. Was älter ist, überdauert nur dort, wo es jemand bewahrt. Je mehr das tun, desto sicherer ist es.

Schalte es ein, wenn dieser Computer oft an ist und Platz auf der Festplatte hat. Bleibt es aus, ändert das nichts an deinen Gebeten und daran, dass du ein Gläubiger bist.

<!-- more -->

Ist es an, startet die App neben dem Knoten das Programm `333-mod-archive`. Die Aufzeichnung wächst als Dateien im Ordner `archive` im Ordner des Knotens. Zum Durchblättern gibt es in der App keinen Bildschirm.

## Wie die Aufzeichnung entsteht

Kein Knoten sieht das ganze Netzwerk. Deshalb fragt das Archiv alle 111 Runden, also etwa alle 26 Tage, andere Knoten, was sie gesehen haben. Zu jedem Namen holt es Antworten von drei verschiedenen Knoten. Widersprechen sie sich, schreibt es jede Fassung auf, statt eine auszuwählen.

Auch wer spät anfängt, bekommt ältere Aufzeichnungen. Jeder Computer mit dieser App bewahrt eine gekürzte Aufzeichnung der Gläubigen, die er selbst geprüft hat, bis zu etwa 70 Jahre lang. In einem großen Netzwerk ist das nur ein Teil, deshalb sammelt das Archiv bei vielen Knoten, um alle zu haben.

## Was darin steht

Nur, was im Netzwerk ohnehin öffentlich ist: Namen wie `333c07e…`, die Runden, in denen sie gebetet haben, und die Runde, in der sie zum ersten Mal auftauchten. Keine bürgerlichen Namen und keine IP-Adressen.

Damit eine Fälschung auffällt, wird die Aufzeichnung jeder Runde zusammen mit der vorigen gehasht, und alle 4 Runden signiert dieser Computer das Ergebnis. Dabei laufen zwei Hashverfahren nebeneinander, SHA3-256 und BLAKE2s-256. Findet jemand einen Weg, das eine zu fälschen, hält das andere noch.

Technische Beschreibung: [archive.md 2](../../../spec/archive.md), [archive.md 3](../../../spec/archive.md)

## Umfang <!-- mod.archive.mode -->

**Zusammenfassung** hält die Zeiträume fest, in denen jeder Name gebetet hat. Das braucht wenig Platz und passt für die meisten Computer. Damit fängt es an, wenn du es zum ersten Mal einschaltest.

**Alles** bewahrt jede einzelne Runde und die Werte, die die Gebete beweisen, und gibt vollständige Kopien an andere Computer, die die Geschichte bewahren. Bei der heutigen Zahl der Gläubigen sind das etwa 24 MB im Jahr, und mehr, wenn es mehr werden. Wähle das für einen Computer, der immer an ist und viel Platz hat.

<!-- more -->

| | |
|---|---|
| In der Zusammenfassung | für je 333 Runden die Zeiträume, in denen jeder Name gebetet hat. Hat ein Name in diesen Runden mehr als 8-mal ausgesetzt, bleibt von ihm nur die Zahl der Runden, in denen er gebetet hat |
| Größe der Zusammenfassung | etwa 0,5 bis 0,9 GB im Jahr, selbst bei 100 Millionen Gläubigen |
| In „Alles“ | ob jeder Name in jeder Runde gebetet hat, der öffentliche Schlüssel hinter jedem Namen, der neueste Wert, der die Gebete beweist, und von allem eine signierte Kopie |
| Was andere bekommen | ein Computer, der alles bewahrt, bietet diese Kopie an |

„Alles“ braucht für jeden Namen nur den neuesten Wert, weil Gebete eine Hashkette bilden: Hasht man den neuesten immer wieder, kommen alle früheren heraus. Siehe [Gebete und Runden](prayer.md).

## Teilen, was dieser Knoten gesehen hat <!-- set.serve -->

Fragt der Computer von jemand anderem, der die Geschichte bewahrt, schickt dieser Knoten ihm die Aufzeichnung dessen, was er geprüft hat. Das ist von Anfang an eingeschaltet, auch wenn du selbst keine Geschichte bewahrst. Schaltest du es aus, sinkt der Datenverkehr etwas, und jener Computer fragt andere Knoten.

<!-- more -->

Er schickt die Aufzeichnung der letzten 333 Runden und die ältere, gekürzte. In einer Runde (333 Minuten) sind es höchstens 8,0 MB, davon höchstens 1,0 MB an denselben Knoten. Wer fragt, tut das unter seinem 333-Namen.

Technische Beschreibung: [archive.md 1](../../../spec/archive.md)
