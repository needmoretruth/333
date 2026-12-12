# The network: what this site's node sees of it, as counts, a graph, growth, a map
# and a table.

network-meta-title = Le réseau · 333
network-meta-description = Le réseau 333 tel que le voit le nœud de ce site : croyants, nœuds en prière, sa croissance, tous les nœuds autour du plus ancien, et où ils sont.

network-heading = Le réseau
network-lede = Tous les nœuds sur lesquels veille le nœud de ce site, autour du plus ancien. Une ligne relie un nœud à chaque nœud qui garde ses prières. Choisissez un nœud pour voir ses propres lignes.
network-counts-exact = Le nœud de ce site a vérifié chaque nœud qu’il connaît.
network-counts-estimate = Estimé par le nœud de ce site à partir d’un échantillon de { $held } nœuds.
network-graph-label = Graphe des nœuds
network-find = Trouver votre nœud
network-find-placeholder = Le nom de votre nœud, 3331…
network-find-button = Trouver
network-zoom = Zoom
network-zoom-out = Dézoomer
network-zoom-percent = Zoom, en pour cent
network-zoom-in = Zoomer
network-zoom-fit = Ajuster
network-legend-oldest = Nœud le plus ancien
network-legend-keepers = Garde ses prières
network-legend-identity = Une identité
network-needs-script = Le graphe a besoin de JavaScript. Tous les nœuds sont dans le tableau ci-dessous.
network-growth-title = Croissance
network-growth-joined = Nœuds créés à cette date
network-growth-nodes = Nœuds
network-growth-new = Nouveaux sur 30 jours
# Under the growth chart, the same numbers as text. $from is a date (YYYY-MM-DD, UTC),
# with the hour (HH:MM UTC) when the chart spans under two days;
# $believers and $praying are numbers or a dash.
network-growth-summary = Depuis le { $from }. { $nodes ->
    [one] 1 nœud
   *[other] { $nodes } nœuds
  } aujourd’hui ; au dernier relevé, { $believers } croyants et { $praying } en prière.
network-growth-summary-nodes = Depuis le { $from }. { $nodes ->
    [one] 1 nœud
   *[other] { $nodes } nœuds
  } aujourd’hui.
network-growth-too-few = Le graphique apparaît dès que deux époques sont notées.
network-map-title = Où sont les nœuds
network-map-label = Carte des nœuds
network-map-note = Chaque point représente les nœuds situés dans un même degré de latitude et de longitude, placés d’après l’adresse que donne chaque nœud, jamais plus précisément. Les nœuds derrière Tor sont montrés près de l’oignon, chacun à sa propre place.
network-map-credit = Géolocalisation IP par <a href="https://db-ip.com">DB-IP</a>
network-tags-title = Ce que disent les nœuds
network-tags-note = Sur { $counted } nœuds présents à la dernière époque, { $tagged } ont indiqué quelque chose. « Au total » étend chaque part à tout le réseau, soit environ { $estimate } nœuds.
network-tags-quiet = Sur { $counted } nœuds présents à la dernière époque, aucun n’a encore rien indiqué.
network-tags-note-whole = Sur { $counted } nœuds présents à la dernière époque, { $tagged } ont indiqué quelque chose.
network-tags-figures-whole = { $count ->
    [one] 1 nœud
   *[other] { $count } nœuds
  }, { $share } %
network-tags-affiliation = Appartenance
network-tags-message = Message
network-tags-affiliation-about = Ce à quoi chaque nœud dit appartenir : un pays, un numéro, ou les deux. Son adresse peut se trouver dans un autre pays.
network-tags-message-about = Le mot que chaque nœud a choisi de montrer.
network-tags-none = Non indiqué
network-tags-figures = { $count ->
    [one] 1 nœud
   *[other] { $count } nœuds
  }, { $share } %, environ { $weight } au total
network-all-title = Tous les nœuds
network-join-title = Rejoindre par le nœud de ce site
network-join-then = Ensuite, <code>333-nano status</code> affiche le nom de votre nœud, pour le retrouver ci-dessus.
network-tags-alone = Sans numéro
