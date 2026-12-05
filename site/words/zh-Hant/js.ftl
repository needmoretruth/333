# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = 複製
js-copied = 已複製
js-selected = 已選中
js-state-awake = 本站節點醒著
js-state-not-running = 本站節點沒有執行
js-in-hours = { $h } 小時 { $m } 分鐘後
js-in-minutes = { $m } 分鐘後
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = 網路第 { $n } 個紀元

## The network

js-network-awake = 醒著
js-network-not-running = 沒有執行
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } · 你的
js-network-find-bad = 節點的名字是十六進位制，至少輸入前 6 個字元。
js-network-find-none = 本站節點沒見過叫這個名字的節點。
js-network-find-many = 有 { $count } 個節點以此開頭。請多輸入一些名字。
js-network-find-marked = 已在此裝置上標記為你的。
js-network-role-site = 本站節點
js-network-role-yours = 你的，在此裝置上
js-network-role-none = 網路上的一個節點
js-network-col-name = 名字
js-network-col-state = 本紀元
js-network-epoch = 紀元 { $epoch }
js-network-more = 另有 { $count } 個在下表中
js-network-reach-direct = 直接
js-network-reach-tor = 經由 Tor
js-network-copy-name = 複製名字
js-network-select-name = 選中上面的名字
js-network-mine = 這是我的節點
js-network-tag-site = 本站
js-network-tag-yours = 你的
js-network-empty = 本站節點還沒見過其他節點。

## Where we are

js-map-nobody = 沒有人說自己在哪裡。
js-map-all = 所有說明位置的
# Nodes this site's node knows of, on the roll or its founder, that left no statement on
# the board; with the row above, the count the network page shows.
js-map-dot = { $count } 個節點

## The board

js-board-said = 紀元 { $epoch } 由 { $node } 說出
js-board-site = 本站節點
js-board-tor = 經由 Tor
