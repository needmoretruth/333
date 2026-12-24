# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = Copier
js-copied = Copié
js-selected = Sélectionné
js-terminal = Terminal
js-state-awake = Le nœud de ce site est éveillé
js-state-not-running = Le nœud de ce site ne tourne pas
js-in-hours = dans { $h } h { $m } min
js-in-minutes = dans { $m } min

## The network

js-network-state-praying = En prière
js-network-state-believer = Croyant
js-network-state-new = Pas encore croyant
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } (le vôtre)
js-network-find-start = Le nom de chaque nœud commence par 333.
js-network-find-letter = Un nom ne contient que les chiffres de 0 à 9 et les lettres de a à f.
js-network-find-short = Tapez au moins les 6 premiers caractères du nom.
js-network-find-long = Un nom compte 64 caractères, et il y en a { $count } ici.
js-network-find-none = Le nœud de ce site ne veille sur aucun nœud de ce nom.
js-network-find-many = { $count } nœuds commencent ainsi. Tapez davantage du nom.
js-network-find-marked = Marqué comme le vôtre sur cet appareil.
js-network-close = Fermer
js-network-widen = Glissez pour élargir. Double-clic pour la taille normale.
js-network-role-oldest = Le nœud le plus ancien
js-network-role-site = Le nœud de ce site
js-network-role-yours = Le vôtre, sur cet appareil
js-network-role-none = Un nœud du réseau
js-network-col-name = Nom
js-network-col-state = Maintenant
js-network-col-created = Créé
js-network-col-prayed = Prières
js-network-col-reach = Accès
js-network-col-country = Pays
js-network-row-keepers = Gardent ses prières
js-network-row-keeps-for = Garde les prières de
js-network-row-identity = Même nom
js-network-epoch = tour { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $present } sur { $marked } tours
js-network-more = et { $count } de plus
js-network-reach-direct = Directement
js-network-reach-door = Par un autre nœud
js-network-reach-tor = Par Tor
js-network-reach-none = Aucune adresse déclarée
js-network-copy-name = Copier le nom
js-network-select-name = Sélectionnez le nom ci-dessus
js-network-mine = C’est mon nœud
js-network-tag-site = ce site
js-network-tag-group = partage un nom
js-network-tag-yours = le vôtre
js-network-empty = Le nœud de ce site ne veille encore sur aucun autre nœud.

## The map

js-map-unknown = Adresse non située
js-map-nobody = Le nœud de ce site ne veille encore sur aucun nœud.
js-map-all = Tous les nœuds
js-map-dot = { $count ->
    [one] { $count } nœud
   *[other] { $count } nœuds
  }

## The board

js-board-said = Dit au tour { $epoch } par { $node }
js-board-site = le nœud de ce site
js-board-tor = par Tor
