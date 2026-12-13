# Status: the network now, how it has been one epoch at a time, and this site's machine.

status-meta-title = Stato · 333
status-meta-description = Kiel fartas la reto 333 nun kaj kiel ĝi fartis, rondo post rondo: kredantoj, nodoj preĝantaj nun, kaj ĉu la nodo kaj maŝino de ĉi tiu retejo daŭre funkciis.
status-heading = Stato
status-lede = La nodo de ĉi tiu retejo rigardas la reton ĉiujn 15 sekundojn kaj notas la nombrojn unufoje en ĉiu rondo.
status-now-title = Nun
status-site-node = La nodo de ĉi tiu retejo
status-site-running = Funkcias
status-site-stopped = Ne funkcias
status-time-title = Laŭ la tempo
status-time-lede = Unu specimeno por ĉiu rondo: la lastaj nombroj, kiujn la nodo de ĉi tiu retejo donis antaŭ la fino de la rondo. Breĉo en linio estas rondo, kiun neniu notis.
status-chart-recent-title = La lastaj 333 rondoj
status-chart-all-title = Ĉio notita
# Under each chart, the same numbers as text. Every $variable is a number or a date
# (YYYY-MM-DD, UTC), or a dash when there is none.
status-chart-summary = Rondoj { $first } ĝis { $last }, de { $from } ĝis { $to }. Kredantoj: plej malmulte { $believers_low }, plej multe { $believers_high }, laste { $believers_latest }. Preĝas nun: plej malmulte { $praying_low }, plej multe { $praying_high }, laste { $praying_latest }.
status-chart-too-few = Malpli ol du rondoj estas notitaj por ĉi tiu periodo, do ankoraŭ ne estas linio por desegni.
status-machine-title = La maŝino de ĉi tiu retejo
status-release = Eldono
status-deployed = Instalita
status-observed = Laste rigardis la nodon
status-age = { $unit ->
    [seconds] { $n ->
        [one] antaŭ 1 sekundo.
       *[other] antaŭ { $n } sekundoj.
    }
    [minutes] { $n ->
        [one] antaŭ 1 minuto.
       *[other] antaŭ { $n } minutoj.
    }
    [hours] { $n ->
        [one] antaŭ 1 horo.
       *[other] antaŭ { $n } horoj.
    }
   *[days] { $n ->
        [one] antaŭ 1 tago.
       *[other] antaŭ { $n } tagoj.
    }
}
status-observed-running = Ĝi ruliĝis.
status-observed-not-running = Ĝi ne ruliĝis.
status-uptime = Maŝino funkcias de
status-uptime-value = { $days ->
    [one] 1 tago
   *[other] { $days } tagoj
}, { $hours ->
    [one] 1 horo
   *[other] { $hours } horoj
}
status-elsewhere = Ĉiuj nodoj estas sur <a href="{ $base }/network">la reta paĝo</a>, kaj kie ili estas, sur <a href="{ $base }/network#map">la mapo</a>.
status-json = La samaj nombroj por programo: <a href="/api/status">/api/status</a>.
