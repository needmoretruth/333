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
js-terminal = Terminal
js-state-awake = El nodo de este sitio está despierto
js-state-not-running = El nodo de este sitio no está en marcha
js-in-hours = en { $h } h { $m } min
js-in-minutes = en { $m } min
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = época n.º { $n } de la red

## The network

js-network-state-praying = Orando ahora
js-network-state-believer = Creyente
js-network-state-new = Aún no es creyente
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } (tuyo)
js-network-find-bad = El nombre de un nodo empieza por 3331. Escribe al menos sus 6 primeros caracteres.
js-network-find-none = El nodo de este sitio no vigila ningún nodo con ese nombre.
js-network-find-many = { $count } nodos empiezan así. Escribe más del nombre.
js-network-find-marked = Marcado como tuyo en este dispositivo.
js-network-close = Cerrar
js-network-role-oldest = El nodo más antiguo
js-network-role-site = El nodo de este sitio
js-network-role-yours = Tuyo, en este dispositivo
js-network-role-none = Un nodo de la red
js-network-col-name = Nombre
js-network-col-state = Ahora
js-network-col-created = Creado
js-network-col-prayed = Oraciones
js-network-col-reach = Conexión
js-network-col-country = País
js-network-row-keepers = Guardan sus oraciones
js-network-row-keeps-for = Guarda oraciones de
js-network-row-identity = Misma identidad
js-network-epoch = época { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $present } de { $marked } épocas
js-network-more = y { $count } más
js-network-reach-direct = Directamente
js-network-reach-door = A través de otro nodo
js-network-reach-tor = Por Tor
js-network-reach-none = Sin dirección declarada
js-network-copy-name = Copiar nombre
js-network-select-name = Selecciona el nombre de arriba
js-network-mine = Este es mi nodo
js-network-tag-site = este sitio
js-network-tag-group = comparte identidad
js-network-tag-threes = { $threes } treses
js-network-tag-yours = tuyo
js-network-empty = El nodo de este sitio aún no vigila ningún otro nodo.

## The map

js-map-unknown = Dirección sin ubicar
js-map-nobody = El nodo de este sitio aún no vigila ningún nodo.
js-map-all = Todos los nodos
js-map-dot = { $count ->
    [one] { $count } nodo
   *[other] { $count } nodos
  }

## The board

js-board-said = Dicho en la época { $epoch } por { $node }
js-board-site = el nodo de este sitio
js-board-tor = por Tor
