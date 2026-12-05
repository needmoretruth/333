# What the pages' scripts say. Each page carries all of these as JSON, and the server
# writes the same words wherever it puts the same thing into a page before any script
# runs.
#
# A message here may hold { $variables } and at most one selector on a variable, and
# nothing else: the scripts fill these in themselves, without Fluent.

## Every page

js-copy = 复制
js-copied = 已复制
js-selected = 已选中
js-state-awake = 本站节点醒着
js-state-not-running = 本站节点没有运行
js-in-hours = { $h } 小时 { $m } 分钟后
js-in-minutes = { $m } 分钟后
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = 网络第 { $n } 个纪元

## The network

js-network-awake = 醒着
js-network-not-running = 没有运行
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name } · 你的
js-network-find-bad = 节点的名字是十六进制，至少输入前 6 个字符。
js-network-find-none = 本站节点没见过叫这个名字的节点。
js-network-find-many = 有 { $count } 个节点以此开头。请多输入一些名字。
js-network-find-marked = 已在此设备上标记为你的。
js-network-role-site = 本站节点
js-network-role-yours = 你的，在此设备上
js-network-role-none = 网络上的一个节点
js-network-col-name = 名字
js-network-col-state = 本纪元
js-network-epoch = 纪元 { $epoch }
js-network-more = 另有 { $count } 个在下表中
js-network-reach-direct = 直接
js-network-reach-tor = 经由 Tor
js-network-copy-name = 复制名字
js-network-select-name = 选中上面的名字
js-network-mine = 这是我的节点
js-network-tag-site = 本站
js-network-tag-yours = 你的
js-network-empty = 本站节点还没见过其他节点。

## Where we are

js-map-nobody = 没有人说自己在哪里。
js-map-all = 所有说明位置的
# Nodes this site's node knows of, on the roll or its founder, that left no statement on
# the board; with the row above, the count the network page shows.
js-map-dot = { $count } 个节点

## The board

js-board-said = 纪元 { $epoch } 由 { $node } 说出
js-board-site = 本站节点
js-board-tor = 经由 Tor
