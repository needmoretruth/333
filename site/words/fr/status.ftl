# Status: the network now, how it has been one epoch at a time, and this site's machine.

status-meta-title = État · 333
status-meta-description = Comment va le réseau 333 maintenant et comment il est allé, époque par époque : croyants, nœuds qui prient maintenant, et si le nœud et la machine de ce site ont continué de tourner.
status-heading = État
status-lede = Le nœud de ce site regarde le réseau toutes les 15 secondes et note les chiffres une fois par époque.
status-now-title = Maintenant
status-site-node = Le nœud de ce site
status-site-running = En marche
status-site-stopped = À l’arrêt
status-time-title = Au fil du temps
status-time-lede = Un relevé par époque : les derniers chiffres donnés par le nœud de ce site avant la fin de l’époque. Un trou dans une ligne est une époque que personne n’a notée.
status-chart-recent-title = Les 333 dernières époques
status-chart-all-title = Tout ce qui a été noté
# Under each chart, the same numbers as text. Every $variable is a number or a date
# (YYYY-MM-DD, UTC), or a dash when there is none.
status-chart-summary = Époques { $first } à { $last }, du { $from } au { $to }. Croyants : minimum { $believers_low }, maximum { $believers_high }, dernier { $believers_latest }. En prière : minimum { $praying_low }, maximum { $praying_high }, dernier { $praying_latest }.
status-chart-too-few = Moins de deux époques sont notées pour cette période, il n’y a donc pas encore de ligne à tracer.
status-machine-title = La machine de ce site
status-release = Version
status-deployed = Déployée
status-observed = Dernier regard sur le nœud
status-age = { $unit ->
    [seconds] { $n ->
        [one] il y a { $n } seconde.
       *[other] il y a { $n } secondes.
    }
    [minutes] { $n ->
        [one] il y a { $n } minute.
       *[other] il y a { $n } minutes.
    }
    [hours] { $n ->
        [one] il y a { $n } heure.
       *[other] il y a { $n } heures.
    }
   *[days] { $n ->
        [one] il y a { $n } jour.
       *[other] il y a { $n } jours.
    }
}
status-observed-running = Il tournait.
status-observed-not-running = Il ne tournait pas.
status-uptime = Machine allumée depuis
status-uptime-value = { $days ->
    [one] 1 jour
   *[other] { $days } jours
}, { $hours ->
    [one] 1 heure
   *[other] { $hours } heures
}
status-elsewhere = Tous les nœuds sont listés sur <a href="{ $base }/network">la page du réseau</a>, et leur emplacement sur <a href="{ $base }/network#map">la carte</a>.
status-json = Les mêmes chiffres pour un programme : <a href="/api/status">/api/status</a>.
