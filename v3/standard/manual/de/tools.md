# Alle Befehle

Führt die Befehle von 333-nano und seinen Modulen in der App aus, ohne Terminal. Im Expertenmodus steht „Alle Befehle“ in den Einstellungen. Um ein Gläubiger zu sein, brauchst du nichts davon.

## Deinem Namen einen neuen Schlüssel geben

Benutze das, wenn jemand den 333-Ordner dieses Computers kopiert haben könnte. Alle Knoten deines Namens gehen auf einen neuen Schlüssel über, und der kopierte Ordner kann nicht mehr für dich beten. Deine bisherigen Gebete kommen mit.

Liegt deine Sicherung auf diesem Computer, geht es sofort. Wenn nicht, tippst du die Sicherung ein, die du aufgeschrieben hast.

<!-- more -->

Laufen Knoten desselben Namens auf anderen Computern, richte sie danach neu ein. Lass den Knoten nach dem Wechsel an, damit andere davon erfahren. Eine Runde reicht.

Technische Beschreibung: [stable.md 4.3](../../../spec/stable.md)

## Deinen Namen beenden

Sagt dem Netzwerk, dass dieser Name nicht mehr betet. Der Name und alle seine Knoten enden, und keine Sicherung bringt sie zurück.

Für eine Pause ist das nicht gedacht. Schalte dafür den Knoten aus, dann kannst du ihn wieder einschalten.

## Module

Jedes Modul lässt sich aktualisieren, neu installieren, auf seine frühere Version zurücksetzen oder entfernen. Ein Klick auf seine Zeile öffnet seine Einstellungen. Eine geänderte Einstellung gilt, sobald du daneben „Speichern“ drückst.

<!-- more -->

Entfernst du ein Modul, bleiben die Daten, die es gesammelt hat. Das Tor, das gerade benutzt wird, lässt sich hier nicht entfernen. Wähle zuerst unter [Verbindung](connection.md) einen anderen Weg.

## Woher Module kommen

Module kommen aus der offiziellen Quelle von 333. Fügst du eine weitere Quelle hinzu, lassen sich auch Module installieren, die mit deren Schlüssel signiert sind. Wer diesen Schlüssel hat, kann Programme ändern, die auf diesem Computer laufen. Füge also nur eine hinzu, der du vertraust.

Ist die offizielle Quelle aus, kommen auch Aktualisierungen von 333 nur aus den Quellen, die du hinzugefügt hast.

## Board

Lies, was ein ESP32-Board meldet, sieh zu, was es ausgibt, und schreib Firmware darauf, die du gebaut hast. Zum ersten Mal eingerichtet wird ein Board in der Liste der Module. Siehe [ESP32-Board](esp32.md).

## Wenn ein Hash oder eine Signatur gebrochen ist

333 prüft Gebete mit Hashes und Signaturen. Wird davon je etwas gebrochen, muss das ganze Netzwerk zum nächsten Verfahren wechseln. Wer den Beweis hat, gibt hier dessen zwei Dateien an, und der Knoten prüft ihn und gibt ihn weiter. Ist der Beweis nicht echt, passiert nichts.

<!-- more -->

Dafür braucht es niemandes Erlaubnis. Jeder Knoten prüft den Beweis selbst, und alle wechseln in derselben Runde.
