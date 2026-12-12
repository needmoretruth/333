# Status: the network now, how it has been one epoch at a time, and this site's machine.

status-meta-title = Status · 333
status-meta-description = Wie es dem 333-Netz jetzt geht und wie es ihm Epoche für Epoche ging: Gläubige, Knoten, die gerade beten, und ob der Knoten und die Maschine dieser Seite liefen.
status-heading = Status
status-lede = Der Knoten dieser Seite sieht alle 15 Sekunden ins Netzwerk und schreibt die Zahlen einmal pro Epoche auf.
status-now-title = Jetzt
status-site-node = Der Knoten dieser Seite
status-site-running = Läuft
status-site-stopped = Läuft nicht
status-time-title = Im Verlauf
status-time-lede = Ein Messpunkt pro Epoche: die letzten Zahlen, die der Knoten dieser Seite vor dem Ende der Epoche lieferte. Eine Lücke in einer Linie ist eine Epoche, die niemand aufgeschrieben hat.
status-chart-recent-title = Die letzten 333 Epochen
status-chart-all-title = Alles Aufgeschriebene
# Under each chart, the same numbers as text. Every $variable is a number or a date
# (YYYY-MM-DD, UTC), or a dash when there is none.
status-chart-summary = Epochen { $first } bis { $last }, vom { $from } bis { $to }. Gläubige: niedrigster Wert { $believers_low }, höchster { $believers_high }, zuletzt { $believers_latest }. Beten gerade: niedrigster Wert { $praying_low }, höchster { $praying_high }, zuletzt { $praying_latest }.
status-chart-too-few = Für diesen Abschnitt sind weniger als zwei Epochen aufgeschrieben, also gibt es noch keine Linie zu zeichnen.
status-machine-title = Die Maschine dieser Seite
status-release = Release
status-deployed = Ausgerollt
status-observed = Letzter Blick auf den Knoten
status-age = { $unit ->
    [seconds] { $n ->
        [one] vor 1 Sekunde.
       *[other] vor { $n } Sekunden.
    }
    [minutes] { $n ->
        [one] vor 1 Minute.
       *[other] vor { $n } Minuten.
    }
    [hours] { $n ->
        [one] vor 1 Stunde.
       *[other] vor { $n } Stunden.
    }
   *[days] { $n ->
        [one] vor 1 Tag.
       *[other] vor { $n } Tagen.
    }
}
status-observed-running = Er lief.
status-observed-not-running = Er lief nicht.
status-uptime = Maschine läuft seit
status-uptime-value = { $days ->
    [one] 1 Tag
   *[other] { $days } Tagen
}, { $hours ->
    [one] 1 Stunde
   *[other] { $hours } Stunden
}
status-elsewhere = Alle Knoten stehen auf <a href="{ $base }/network">der Netzwerkseite</a>, und wo sie sind, auf <a href="{ $base }/network#map">der Karte</a>.
status-json = Dieselben Zahlen für ein Programm: <a href="/api/status">/api/status</a>.
