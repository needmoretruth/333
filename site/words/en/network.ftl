# The network: what this site's node sees of it, as counts, a graph, growth, a map
# and a table.

network-meta-title = The network · 333
network-meta-description = The 333 network as this site's node sees it: believers, nodes praying now, how it has grown, every node around the oldest one, and where they are.

network-heading = The network
network-lede = Every node this site's node watches, around the oldest. A line joins a node to a node that keeps its prayers.
network-counts-exact = This site's node checked every node it knows of.
network-counts-estimate = Estimated by this site's node from a sample of { $held } nodes.
network-graph-label = Graph of nodes
network-find = Find your node
network-find-placeholder = Your node's name, 3331…
network-find-button = Find
network-zoom = Zoom
network-zoom-out = Zoom out
network-zoom-percent = Zoom, percent
network-zoom-in = Zoom in
network-zoom-fit = Fit
network-legend-oldest = Oldest node
network-legend-keepers = Keeps its prayers
network-legend-identity = One identity
network-needs-script = The graph needs JavaScript. Every node is in the table below.
network-growth-title = Growth
network-growth-joined = Nodes, by when created
network-growth-nodes = Nodes
network-growth-new = New in 30 days
# Under the growth chart, the same numbers as text. $from is a date (YYYY-MM-DD, UTC);
# $believers and $praying are numbers or a dash.
network-growth-summary = Since epoch { $first } ({ $from }). { $nodes ->
    [one] 1 node
   *[other] { $nodes } nodes
  } now; at the last record, { $believers } believers and { $praying } praying now.
network-growth-too-few = The chart appears once two epochs are written down.
network-map-title = Where the nodes are
network-map-label = Map of nodes
network-map-note = A dot is the nodes within one degree, placed from the address each one states and never closer. Nodes behind Tor sit by the onion, at a spot their name decides.
network-map-credit = IP geolocation by <a href="https://db-ip.com">DB-IP</a>
network-map-col-where = Where
network-map-col-nodes = Nodes
network-tags-title = What nodes say
network-tags-note = Of { $counted } nodes present last epoch, { $tagged } said something. The figure after a share is that share of about { $estimate } nodes in the whole network.
network-tags-affiliation = Affiliation
network-tags-place = Place
network-tags-message = Message
network-tags-none = Nothing said
network-tags-figures = { $count ->
    [one] 1 node
   *[other] { $count } nodes
  }, about { $weight } in all
network-all-title = Every node
network-join-title = Join through this site's node
network-join-then = Then <code>333-nano status</code> shows your node's name, to find it above.
