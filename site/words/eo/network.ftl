# The network: what this site's node sees of it, as counts, a graph, growth, a map
# and a table.

network-meta-title = La reto · 333
network-meta-description = La reto 333, kiel la nodo de ĉi tiu retejo vidas ĝin: kredantoj, nodoj, kiuj preĝas nun, kiel ĝi kreskis, ĉiuj nodoj ĉirkaŭ la plej malnova, kaj kie ili estas.

network-heading = La reto
network-lede = Ĉiu nodo, kiun la nodo de ĉi tiu retejo gardas, ĉirkaŭ la plej malnova. Linio ligas nodon al ĉiu nodo, kiu tenas ĝiajn preĝojn. Elektu nodon por vidi ĝiajn proprajn liniojn.
network-counts-exact = La nodo de ĉi tiu retejo kontrolis ĉiun nodon, kiun ĝi konas.
network-counts-estimate = Taksita de la nodo de ĉi tiu retejo laŭ specimeno de { $held } nodoj.
network-graph-label = Grafeo de la nodoj
network-find = Trovi vian nodon
network-find-placeholder = La nomo de via nodo, 3331…
network-find-button = Trovi
network-zoom = Zomo
network-zoom-out = Malzomi
network-zoom-percent = Zomo en procentoj
network-zoom-in = Zomi
network-zoom-fit = Adapti
network-legend-oldest = Plej malnova nodo
network-legend-keepers = Tenas ĝiajn preĝojn
network-legend-identity = Unu identeco
network-needs-script = La grafeo bezonas JavaScript. Ĉiuj nodoj estas en la tabelo sube.
network-growth-title = Kresko
network-growth-joined = Nodoj kreitaj ĝis tiam
network-growth-nodes = Nodoj
network-growth-new = Novaj en 30 tagoj
# Under the growth chart, the same numbers as text. $from is a date (YYYY-MM-DD, UTC),
# with the hour (HH:MM UTC) when the chart spans under two days;
# $believers and $praying are numbers or a dash.
network-growth-summary = Ekde { $from }. Nun { $nodes ->
    [one] 1 nodo
   *[other] { $nodes } nodoj
  }; ĉe la lasta registro, { $believers } kredantoj kaj { $praying } preĝantaj nun.
network-growth-summary-nodes = Ekde { $from }. Nun { $nodes ->
    [one] 1 nodo
   *[other] { $nodes } nodoj
  }.
network-growth-too-few = La diagramo aperas, kiam du epokoj estas notitaj.
network-map-title = Kie la nodoj estas
network-map-label = Mapo de la nodoj
network-map-note = Ĉiu punkto montras la nodojn en unu grado de latitudo kaj longitudo, lokitajn laŭ la adreso, kiun ĉiu nodo donas, kaj neniam pli precize. Nodoj malantaŭ Tor aperas apud la cepo, ĉiu en sia propra loko.
network-map-credit = IP-geolokado de <a href="https://db-ip.com">DB-IP</a>
network-tags-title = Kion nodoj diras
network-tags-note = El { $counted } nodoj ĉeestintaj en la lasta epoko, { $tagged } indikis ion. „Entute“ estas ĉiu parto kalkulita por la tuta reto, ĉirkaŭ { $estimate } nodoj.
network-tags-quiet = El { $counted } nodoj ĉeestintaj en la lasta epoko, neniu ankoraŭ indikis ion.
network-tags-note-whole = El { $counted } nodoj ĉeestintaj en la lasta epoko, { $tagged } indikis ion.
network-tags-figures-whole = { $count ->
    [one] 1 nodo
   *[other] { $count } nodoj
  }, { $share } %
network-tags-affiliation = Aparteno
network-tags-message = Mesaĝo
network-tags-affiliation-about = Al kio ĉiu nodo diras aparteni: lando, numero aŭ ambaŭ. Ĝia adreso povas esti en alia lando.
network-tags-message-about = La unu vorto, kiun ĉiu nodo elektis montri.
network-tags-none = Neniu indiko
network-tags-figures = { $count ->
    [one] 1 nodo
   *[other] { $count } nodoj
  }, { $share } %, ĉirkaŭ { $weight } entute
network-all-title = Ĉiuj nodoj
network-join-title = Aliĝi per la nodo de ĉi tiu retejo
network-join-then = Poste <code>333-nano status</code> montras la nomon de via nodo, por trovi ĝin supre.
network-tags-alone = Sen numero
