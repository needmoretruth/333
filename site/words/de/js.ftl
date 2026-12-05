# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = Kopieren
js-copied = Kopiert
js-selected = Ausgewählt
js-state-awake = Der Knoten dieser Seite ist wach
js-state-not-running = Der Knoten dieser Seite läuft nicht
js-in-hours = in { $h } h { $m } min
js-in-minutes = in { $m } min
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = Epoche Nr. { $n } des Netzes

## The network

js-network-awake = Wach
js-network-not-running = Läuft nicht
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } · deiner
js-network-find-bad = Der Name eines Knotens ist hexadezimal; tippe mindestens die ersten 6 Zeichen.
js-network-find-none = Der Knoten dieser Seite hat keinen Knoten mit diesem Namen gesehen.
js-network-find-many = { $count } Knoten beginnen so. Tippe mehr vom Namen.
js-network-find-marked = Auf diesem Gerät als deiner markiert.
js-network-role-site = Der Knoten dieser Seite
js-network-role-yours = Deiner, auf diesem Gerät
js-network-role-none = Ein Knoten im Netzwerk
js-network-col-name = Name
js-network-col-state = Diese Epoche
js-network-epoch = Epoche { $epoch }
js-network-more = und { $count } weitere in der Tabelle unten
js-network-reach-direct = Direkt
js-network-reach-tor = Über Tor
js-network-copy-name = Namen kopieren
js-network-select-name = Wähle den Namen oben aus
js-network-mine = Das ist mein Knoten
js-network-tag-site = diese Seite
js-network-tag-yours = deiner
js-network-empty = Der Knoten dieser Seite hat noch keinen anderen Knoten gesehen.

## Where we are

js-map-nobody = Niemand sagt, wo er ist.
js-map-all = Alle, die es sagen
# Nodes this site's node knows of, on the roll or its founder, that left no statement on
# the board; with the row above, the count the network page shows.
js-map-dot = { $count ->
    [one] { $count } Knoten
   *[other] { $count } Knoten
  }

## The board

js-board-said = Gesagt in Epoche { $epoch } von { $node }
js-board-site = der Knoten dieser Seite
js-board-tor = über Tor
