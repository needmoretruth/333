# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = Kopii
js-copied = Kopiita
js-selected = Elektita
js-terminal = Terminalo
js-state-awake = La nodo de ĉi tiu retejo estas maldorma
js-state-not-running = La nodo de ĉi tiu retejo ne ruliĝas
js-in-hours = post { $h } h { $m } min
js-in-minutes = post { $m } min
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = la { $n }-a epoko de la reto

## The network

js-network-state-praying = Preĝas nun
js-network-state-believer = Kredanto
js-network-state-new = Ankoraŭ ne kredanto
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } (via)
js-network-find-bad = La nomo de nodo komenciĝas per 3331. Tajpu almenaŭ ĝiajn unuajn 6 signojn.
js-network-find-none = La nodo de ĉi tiu retejo ne gardas nodon kun tiu nomo.
js-network-find-many = { $count } nodoj komenciĝas tiel. Tajpu pli de la nomo.
js-network-find-marked = Markita kiel via sur ĉi tiu aparato.
js-network-close = Fermi
js-network-role-oldest = La plej malnova nodo
js-network-role-site = La nodo de ĉi tiu retejo
js-network-role-yours = Via, sur ĉi tiu aparato
js-network-role-none = Nodo de la reto
js-network-col-name = Nomo
js-network-col-state = Nun
js-network-col-created = Kreita
js-network-col-prayed = Preĝoj
js-network-col-reach = Atingo
js-network-col-country = Lando
js-network-row-keepers = Tenas ĝiajn preĝojn
js-network-row-keeps-for = Tenas preĝojn de
js-network-row-identity = Sama identeco
js-network-epoch = Epoko { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $present } el { $marked } epokoj
js-network-more = kaj { $count } pliaj
js-network-reach-direct = Rekte
js-network-reach-door = Tra alia nodo
js-network-reach-tor = Per Tor
js-network-reach-none = Neniu adreso deklarita
js-network-copy-name = Kopii la nomon
js-network-select-name = Elektu la nomon supre
js-network-mine = Ĉi tiu estas mia nodo
js-network-tag-site = ĉi tiu retejo
js-network-tag-group = kunhavas identecon
js-network-tag-threes = { $threes } ciferoj 3
js-network-tag-yours = via
js-network-empty = La nodo de ĉi tiu retejo ankoraŭ ne gardas alian nodon.

## The map

js-map-unknown = Adreso ne lokita
js-map-nobody = La nodo de ĉi tiu retejo ankoraŭ ne gardas nodon.
js-map-all = Ĉiuj nodoj
js-map-dot = { $count ->
    [one] { $count } nodo
   *[other] { $count } nodoj
  }

## The board

js-board-said = Dirita en epoko { $epoch } de { $node }
js-board-site = la nodo de ĉi tiu retejo
js-board-tor = per Tor
