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
js-terminal = 終端機
js-state-awake = 本站節點醒著
js-state-not-running = 本站節點沒有執行
js-in-hours = { $h } 小時 { $m } 分鐘後
js-in-minutes = { $m } 分鐘後
# Beside the epoch number: which epoch of the network it is, counted from the epoch
# its oldest node was created in, which is the first.
js-line-epoch = 網路第 { $n } 個紀元

## The network

js-network-state-praying = 正在祈禱
js-network-state-believer = 信徒
js-network-state-new = 尚未成為信徒
# Under a node in the graph, once its owner has marked it.
js-network-yours-label = { $name }（你的）
js-network-find-bad = 節點的名字以 3331 開頭。請至少輸入前 6 個字元。
js-network-find-none = 本站節點守望的節點中沒有這個名字。
js-network-find-many = 有 { $count } 個節點以此開頭。請多輸入一些名字。
js-network-find-marked = 已在此裝置上標記為你的。
js-network-close = 關閉
js-network-role-oldest = 最早的節點
js-network-role-site = 本站節點
js-network-role-yours = 你的，在此裝置上
js-network-role-none = 網路中的一個節點
js-network-col-name = 名字
js-network-col-state = 現在
js-network-col-created = 建立
js-network-col-prayed = 祈禱
js-network-col-reach = 連線
js-network-col-country = 國家
js-network-row-keepers = 保管其祈禱的節點
js-network-row-keeps-for = 為其保管祈禱的節點
js-network-row-identity = 同一身分
js-network-epoch = 紀元 { $epoch }
# Epochs this node was present in, of those this site's node marked it in.
js-network-prayed = { $marked } 個紀元中有 { $present } 個
js-network-more = 另有 { $count } 個
js-network-reach-direct = 直接
js-network-reach-door = 經由另一個節點
js-network-reach-tor = 經由 Tor
js-network-reach-none = 未聲明位址
js-network-copy-name = 複製名字
js-network-select-name = 選中上面的名字
js-network-mine = 這是我的節點
js-network-tag-site = 本站
js-network-tag-group = 共用身分
js-network-tag-threes = { $threes } 個 3
js-network-tag-yours = 你的
js-network-empty = 本站節點還沒有守望其他節點。

## The map

js-map-unknown = 無法定位的位址
js-map-nobody = 本站節點還沒有守望任何節點。
js-map-all = 所有節點
js-map-dot = { $count } 個節點

## The board

js-board-said = 紀元 { $epoch } 由 { $node } 說出
js-board-site = 本站節點
js-board-tor = 經由 Tor
