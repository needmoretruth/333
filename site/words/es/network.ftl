# The network: what this site's node sees of it, as counts, a graph, growth, a map
# and a table.

network-meta-title = La red · 333
network-meta-description = La red 333 tal como la ve el nodo de este sitio: creyentes, nodos orando ahora, cómo ha crecido, todos los nodos alrededor del más antiguo y dónde están.

network-heading = La red
network-lede = Todos los nodos que vigila el nodo de este sitio, alrededor del más antiguo. Una línea une un nodo con cada nodo que guarda sus oraciones. Elige un nodo para ver sus propias líneas.
network-counts-exact = El nodo de este sitio comprobó cada nodo que conoce.
network-counts-estimate = Estimado por el nodo de este sitio a partir de una muestra de { $held } nodos.
network-graph-label = Grafo de nodos
network-find = Busca tu nodo
network-find-placeholder = El nombre de tu nodo, 3331…
network-find-button = Buscar
network-zoom = Zoom
network-zoom-out = Alejar
network-zoom-percent = Zoom, en porcentaje
network-zoom-in = Acercar
network-zoom-fit = Ajustar
network-legend-oldest = Nodo más antiguo
network-legend-keepers = Guarda sus oraciones
network-legend-identity = Una identidad
network-needs-script = El grafo necesita JavaScript. Todos los nodos están en la tabla de abajo.
network-growth-title = Crecimiento
network-growth-joined = Nodos creados hasta entonces
network-growth-nodes = Nodos
network-growth-new = Nuevos en 30 días
# Under the growth chart, the same numbers as text. $from is a date (YYYY-MM-DD, UTC),
# with the hour (HH:MM UTC) when the chart spans under two days;
# $believers and $praying are numbers or a dash.
network-growth-summary = Desde { $from }. Ahora { $nodes ->
    [one] 1 nodo
   *[other] { $nodes } nodos
  }; en el último registro, { $believers } creyentes y { $praying } orando ahora.
network-growth-summary-nodes = Desde { $from }. Ahora { $nodes ->
    [one] 1 nodo
   *[other] { $nodes } nodos
  }.
network-growth-too-few = El gráfico aparece cuando hay dos épocas anotadas.
network-map-title = Dónde están los nodos
network-map-label = Mapa de nodos
network-map-note = Cada punto representa los nodos que hay en un grado de latitud y longitud, situados según la dirección que da cada nodo y nunca con más precisión. Los nodos detrás de Tor aparecen junto a la cebolla, cada uno en su propio sitio.
network-map-credit = Geolocalización IP de <a href="https://db-ip.com">DB-IP</a>
network-tags-title = Lo que dicen los nodos
network-tags-note = De { $counted } nodos presentes en la última época, { $tagged } indicaron algo. «En total» es cada proporción llevada a toda la red, unos { $estimate } nodos.
network-tags-quiet = De { $counted } nodos presentes en la última época, ninguno ha indicado nada todavía.
network-tags-note-whole = De { $counted } nodos presentes en la última época, { $tagged } indicaron algo.
network-tags-figures-whole = { $count ->
    [one] 1 nodo
   *[other] { $count } nodos
  }, { $share } %
network-tags-affiliation = Afiliación
network-tags-message = Mensaje
network-tags-affiliation-about = A qué dice pertenecer cada nodo: un país, un número o ambos. Su dirección puede estar en otro país.
network-tags-message-about = La palabra que cada nodo eligió mostrar.
network-tags-none = Sin indicar
network-tags-figures = { $count ->
    [one] 1 nodo
   *[other] { $count } nodos
  }, { $share } %, unos { $weight } en total
network-all-title = Todos los nodos
network-join-title = Únete a través del nodo de este sitio
network-join-then = Luego <code>333-nano status</code> muestra el nombre de tu nodo, para buscarlo arriba.
network-tags-alone = Sin número
