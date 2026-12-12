# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = Copy
js-copied = Copied
js-selected = Selected
js-terminal = Terminal
js-state-awake = This site's node is awake
js-state-not-running = This site's node is not running
js-in-hours = in { $h } h { $m } min
js-in-minutes = in { $m } min
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = the network's { NUMBER($n, type: "ordinal") ->
    [one] { $n }st
    [two] { $n }nd
    [few] { $n }rd
   *[other] { $n }th
  } epoch

## The network

js-network-state-praying = Praying now
js-network-state-believer = Believer
js-network-state-new = Not yet a believer
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } (yours)
js-network-find-bad = A node's name begins with 3331. Type at least its first 6 characters.
js-network-find-none = This site's node does not watch a node with that name.
js-network-find-many = { $count } nodes begin with that. Type more of the name.
js-network-find-marked = Marked as yours on this device.
js-network-close = Close
js-network-role-oldest = The oldest node
js-network-role-site = This site's node
js-network-role-yours = Yours, on this device
js-network-role-none = A node of the network
js-network-col-name = Name
js-network-col-state = Now
js-network-col-created = Created
js-network-col-prayed = Prayed
js-network-col-reach = Reached
js-network-col-country = Country
js-network-row-keepers = Keeps its prayers
js-network-row-keeps-for = Keeps prayers of
js-network-row-identity = Same identity
js-network-epoch = epoch { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $present } of { $marked } epochs
js-network-more = and { $count } more
js-network-reach-direct = Directly
js-network-reach-door = Through another node
js-network-reach-tor = Through Tor
js-network-reach-none = No address stated
js-network-copy-name = Copy name
js-network-select-name = Select the name above
js-network-mine = This is my node
js-network-tag-site = this site
js-network-tag-group = shares an identity
js-network-tag-threes = { $threes } threes
js-network-tag-yours = yours
js-network-empty = This site's node does not watch another node yet.

## The map

js-map-unknown = Address not placed
js-map-nobody = This site's node does not watch a node yet.
js-map-all = All nodes
js-map-dot = { $count ->
    [one] { $count } node
   *[other] { $count } nodes
  }

## The board

js-board-said = Said in epoch { $epoch } by { $node }
js-board-site = this site's node
js-board-tor = through Tor
