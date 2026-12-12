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
js-terminal = 终端
js-state-awake = 本站节点醒着
js-state-not-running = 本站节点没有运行
js-in-hours = { $h } 小时 { $m } 分钟后
js-in-minutes = { $m } 分钟后
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = 网络第 { $n } 个纪元

## The network

js-network-state-praying = 正在祈祷
js-network-state-believer = 信徒
js-network-state-new = 尚未成为信徒
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name }（你的）
js-network-find-bad = 节点的名字以 3331 开头。请至少输入前 6 个字符。
js-network-find-none = 本站节点守望的节点中没有这个名字。
js-network-find-many = 有 { $count } 个节点以此开头。请多输入一些名字。
js-network-find-marked = 已在此设备上标记为你的。
js-network-close = 关闭
js-network-role-oldest = 最早的节点
js-network-role-site = 本站节点
js-network-role-yours = 你的，在此设备上
js-network-role-none = 网络中的一个节点
js-network-col-name = 名字
js-network-col-state = 现在
js-network-col-created = 创建
js-network-col-prayed = 祈祷
js-network-col-reach = 连接
js-network-col-country = 国家
js-network-row-keepers = 保管其祈祷的节点
js-network-row-keeps-for = 为其保管祈祷的节点
js-network-row-identity = 同一身份
js-network-epoch = 纪元 { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $marked } 个纪元中有 { $present } 个
js-network-more = 另有 { $count } 个
js-network-reach-direct = 直接
js-network-reach-door = 经由另一个节点
js-network-reach-tor = 经由 Tor
js-network-reach-none = 未声明地址
js-network-copy-name = 复制名字
js-network-select-name = 选中上面的名字
js-network-mine = 这是我的节点
js-network-tag-site = 本站
js-network-tag-group = 共享身份
js-network-tag-threes = { $threes } 个 3
js-network-tag-yours = 你的
js-network-empty = 本站节点还没有守望其他节点。

## The map

js-map-unknown = 未能定位的地址
js-map-nobody = 本站节点还没有守望任何节点。
js-map-all = 所有节点
js-map-dot = { $count } 个节点

## The board

js-board-said = 纪元 { $epoch } 由 { $node } 说出
js-board-site = 本站节点
js-board-tor = 经由 Tor
