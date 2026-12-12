# The network: what this site's node sees of it, as counts, a graph, growth, a map
# and a table.

network-meta-title = The network · 333
network-meta-description = The 333 network as this site's node sees it: believers, nodes praying now, how it has grown, every node around the oldest one, and where they are.

network-heading = The network
network-lede = Every node this site's node watches, around the oldest. A line joins a node to each node that keeps its prayers. Choose a node to see its own lines.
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
network-growth-joined = Nodes created by then
network-growth-nodes = Nodes
network-growth-new = New in 30 days
# Under the growth chart, the same numbers as text. $from is a date (YYYY-MM-DD, UTC),
# with the hour (HH:MM UTC) when the chart spans under two days;
# $believers and $praying are numbers; without a record the next line stands instead.
network-growth-summary = Since { $from }. { $nodes ->
    [one] 1 node
   *[other] { $nodes } nodes
  } now; at the last record, { $believers } believers and { $praying } praying now.
network-growth-summary-nodes = Since { $from }. { $nodes ->
    [one] 1 node
   *[other] { $nodes } nodes
  } now.
network-growth-too-few = The chart appears once two epochs are written down.
network-map-title = Where the nodes are
network-map-label = Map of nodes
network-map-note = Each dot stands for the nodes in one degree of latitude and longitude, placed from the address each node gives and never more precisely. Nodes behind Tor are shown beside the onion, each at a spot of its own.
network-map-credit = IP geolocation by <a href="https://db-ip.com">DB-IP</a>
network-tags-title = What nodes say
network-tags-note = Of { $counted } nodes present last epoch, { $tagged } said something. “In all” scales each share up to the whole network, about { $estimate } nodes.
network-tags-quiet = Of { $counted } nodes present last epoch, none has said anything yet.
network-tags-note-whole = Of { $counted } nodes present last epoch, { $tagged } said something.
network-tags-figures-whole = { $count ->
    [one] 1 node
   *[other] { $count } nodes
  }, { $share }%
network-tags-affiliation = Affiliation
network-tags-message = Message
network-tags-affiliation-about = What each node says it belongs to: a country, a number, or both. Its address may be in another country.
network-tags-message-about = The one word each node chose to show.
network-tags-none = Nothing said
network-tags-figures = { $count ->
    [one] 1 node
   *[other] { $count } nodes
  }, { $share }%, about { $weight } in all
network-all-title = Every node
network-join-title = Join through this site's node
network-join-then = Then <code>333-nano status</code> shows your node's name, to find it above.
network-tags-alone = No number
