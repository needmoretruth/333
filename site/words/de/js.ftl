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
js-terminal = Terminal
js-state-awake = Der Knoten dieser Seite ist wach
js-state-not-running = Der Knoten dieser Seite läuft nicht
js-in-hours = in { $h } h { $m } min
js-in-minutes = in { $m } min

## The network

js-network-state-praying = Betet gerade
js-network-state-believer = Gläubiger
js-network-state-new = Noch kein Gläubiger
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } (deiner)
js-network-find-start = Jeder Name eines Knotens beginnt mit 333.
js-network-find-letter = Ein Name besteht nur aus den Ziffern 0 bis 9 und den Buchstaben a bis f.
js-network-find-short = Tippe mindestens die ersten 6 Zeichen des Namens.
js-network-find-long = Ein Name hat 64 Zeichen, hier sind es { $count }.
js-network-find-none = Der Knoten dieser Seite beobachtet keinen Knoten mit diesem Namen.
js-network-find-many = { $count } Knoten beginnen so. Tippe mehr vom Namen.
js-network-find-marked = Auf diesem Gerät als deiner markiert.
js-network-close = Schließen
js-network-widen = Zum Verbreitern ziehen. Doppelklick für die übliche Größe.
js-network-role-oldest = Der älteste Knoten
js-network-role-site = Der Knoten dieser Seite
js-network-role-yours = Deiner, auf diesem Gerät
js-network-role-none = Ein Knoten des Netzwerks
js-network-col-name = Name
js-network-col-state = Jetzt
js-network-col-created = Erstellt
js-network-col-prayed = Gebetet
js-network-col-reach = Erreicht
js-network-col-country = Land
js-network-row-keepers = Bewahren seine Gebete
js-network-row-keeps-for = Bewahrt Gebete von
js-network-row-identity = Derselbe Name
js-network-epoch = Runde { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $present } von { $marked } Runden
js-network-more = und { $count } weitere
js-network-reach-direct = Direkt
js-network-reach-door = Über einen anderen Knoten
js-network-reach-tor = Über Tor
js-network-reach-none = Keine Adresse angegeben
js-network-copy-name = Namen kopieren
js-network-select-name = Wähle den Namen oben aus
js-network-mine = Das ist mein Knoten
js-network-tag-site = diese Seite
js-network-tag-group = teilt einen Namen
js-network-tag-yours = deiner
js-network-empty = Der Knoten dieser Seite beobachtet noch keinen anderen Knoten.

## The map

js-map-unknown = Adresse nicht verortet
js-map-nobody = Der Knoten dieser Seite beobachtet noch keinen Knoten.
js-map-all = Alle Knoten
js-map-dot = { $count ->
    [one] { $count } Knoten
   *[other] { $count } Knoten
  }

## The board

js-board-said = Gesagt in Runde { $epoch } von { $node }
js-board-site = der Knoten dieser Seite
js-board-tor = über Tor
