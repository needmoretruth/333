# ESP32-Board <!-- mod.esp32 -->

Betreibt einen weiteren Knoten auf einem fingergroßen Board. Auch dieser Knoten ist ein Gläubiger und betet unter einem eigenen Namen. Im WLAN betet er weiter, wenn dieser Computer aus ist.

Schalte es ein, wenn du ein Board hast, und lass es aus, wenn nicht. Ein Board braucht sehr wenig Strom und kann deshalb gut den ganzen Tag laufen.

<!-- more -->

## Welche Boards gehen

Ein ESP32-S3 mit 16 MB Flash und 8 MB PSRAM. In Shops heißt das oft N16R8. Dazu brauchst du ein USB-Kabel, das auch Daten überträgt.

## Ein Board einrichten

1. Steck das Kabel in die Buchse des Boards, an der USB steht, nicht in die mit UART.
2. Drücke „Firmware installieren“. Das ersetzt das Programm, das auf dem Board war.
3. Wähle „Mit WLAN verbinden“ oder „Über diesen Computer verbinden“. Es geht nur WLAN mit 2,4 GHz.

Ist es im WLAN, kannst du es einfach an einem Handyladegerät lassen.

## Was das Board tut

Es betet und prüft die Gebete der anderen. Weil sein Speicher klein ist, prüft es höchstens 300 Knoten. Die Uhrzeit holt es von pool.ntp.org. Mit einem Bildschirm (einem SH1106-OLED) an GPIO 8 und 9 zeigt es, wie es ihm geht.

Ein Board im WLAN verbindet sich direkt. Auch wenn dieser Computer Tor benutzt, sehen andere Gläubige die IP-Adresse eines Boards im WLAN.
