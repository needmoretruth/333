# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = Copiar
js-copied = Copiado
js-selected = Seleccionado
js-state-awake = El nodo de este sitio está despierto
js-state-not-running = El nodo de este sitio no está en marcha
js-in-hours = en { $h } h { $m } min
js-in-minutes = en { $m } min
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = época n.º { $n } de la red

## The network

js-network-awake = Despierto
js-network-not-running = No está en marcha
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } · tuyo
js-network-find-bad = El nombre de un nodo es hexadecimal; escribe al menos sus 6 primeros caracteres.
js-network-find-none = El nodo de este sitio no ha visto ningún nodo con ese nombre.
js-network-find-many = { $count } nodos empiezan así. Escribe más del nombre.
js-network-find-marked = Marcado como tuyo en este dispositivo.
js-network-role-site = El nodo de este sitio
js-network-role-yours = Tuyo, en este dispositivo
js-network-role-none = Un nodo de la red
js-network-col-name = Nombre
js-network-col-state = Esta época
js-network-epoch = época { $epoch }
js-network-more = y { $count } más en la tabla de abajo
js-network-reach-direct = Directamente
js-network-reach-tor = Por Tor
js-network-copy-name = Copiar nombre
js-network-select-name = Selecciona el nombre de arriba
js-network-mine = Este es mi nodo
js-network-tag-site = este sitio
js-network-tag-yours = tuyo
js-network-empty = El nodo de este sitio aún no ha visto ningún otro nodo.

## Where we are

js-map-nobody = Nadie dice dónde está.
js-map-all = Todos los que lo dicen
# Nodes this site's node knows of, on the roll or its founder, that left no statement on
# the board; with the row above, the count the network page shows.
js-map-dot = { $count ->
    [one] { $count } nodo
   *[other] { $count } nodos
  }

## The board

js-board-said = Dicho en la época { $epoch } por { $node }
js-board-site = el nodo de este sitio
js-board-tor = por Tor
