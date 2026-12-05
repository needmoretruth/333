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
js-state-awake = Le nœud de ce site est éveillé
js-state-not-running = Le nœud de ce site ne tourne pas
js-in-hours = dans { $h } h { $m } min
js-in-minutes = dans { $m } min
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = époque n° { $n } du réseau

## The network

js-network-awake = Éveillé
js-network-not-running = Ne tourne pas
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } · le vôtre
js-network-find-bad = Le nom d’un nœud est en hexadécimal ; tapez au moins ses 6 premiers caractères.
js-network-find-none = Le nœud de ce site n’a vu aucun nœud de ce nom.
js-network-find-many = { $count } nœuds commencent ainsi. Tapez davantage du nom.
js-network-find-marked = Marqué comme le vôtre sur cet appareil.
js-network-role-site = Le nœud de ce site
js-network-role-yours = Le vôtre, sur cet appareil
js-network-role-none = Un nœud du réseau
js-network-col-name = Nom
js-network-col-state = Cette époque
js-network-epoch = époque { $epoch }
js-network-more = et { $count } de plus dans le tableau ci-dessous
js-network-reach-direct = Directement
js-network-reach-tor = Par Tor
js-network-copy-name = Copier le nom
js-network-select-name = Sélectionnez le nom ci-dessus
js-network-mine = C’est mon nœud
js-network-tag-site = ce site
js-network-tag-yours = le vôtre
js-network-empty = Le nœud de ce site n’a encore vu aucun autre nœud.

## Where we are

js-map-nobody = Personne ne dit où il est.
js-map-all = Tous ceux qui le disent
# Nodes this site's node knows of, on the roll or its founder, that left no statement on
# the board; with the row above, the count the network page shows.
js-map-dot = { $count ->
    [one] { $count } nœud
   *[other] { $count } nœuds
  }

## The board

js-board-said = Dit à l’époque { $epoch } par { $node }
js-board-site = le nœud de ce site
js-board-tor = par Tor
