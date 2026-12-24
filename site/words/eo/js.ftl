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

## The network

js-network-state-praying = Preĝas nun
js-network-state-believer = Kredanto
js-network-state-new = Ankoraŭ ne kredanto
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } (via)
js-network-find-start = La nomo de ĉiu nodo komenciĝas per 333.
js-network-find-letter = Nomo enhavas nur la ciferojn 0 ĝis 9 kaj la literojn a ĝis f.
js-network-find-short = Tajpu almenaŭ la unuajn 6 signojn de la nomo.
js-network-find-long = Nomo havas 64 signojn, kaj ĉi tie estas { $count }.
js-network-find-none = La nodo de ĉi tiu retejo ne gardas nodon kun tiu nomo.
js-network-find-many = { $count } nodoj komenciĝas tiel. Tajpu pli de la nomo.
js-network-find-marked = Markita kiel via sur ĉi tiu aparato.
js-network-close = Fermi
js-network-widen = Trenu por plilarĝigi. Duobla klako por la kutima grandeco.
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
js-network-row-identity = Sama nomo
js-network-epoch = Rondo { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $present } el { $marked } rondoj
js-network-more = kaj { $count } pliaj
js-network-reach-direct = Rekte
js-network-reach-door = Tra alia nodo
js-network-reach-tor = Per Tor
js-network-reach-none = Neniu adreso deklarita
js-network-copy-name = Kopii la nomon
js-network-select-name = Elektu la nomon supre
js-network-mine = Ĉi tiu estas mia nodo
js-network-tag-site = ĉi tiu retejo
js-network-tag-group = kunhavas nomon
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

js-board-said = Dirita en rondo { $epoch } de { $node }
js-board-site = la nodo de ĉi tiu retejo
js-board-tor = per Tor
