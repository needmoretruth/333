# The network: what this site's node sees of it, as counts, a graph, growth, a map
# and a table.

network-meta-title = ネットワーク · 333
network-meta-description = このサイトのノードから見た333ネットワークです。信者、いま祈っているノード、これまでの成長、最も古いノードを囲むすべてのノード、そしてノードのある場所を示します。

network-heading = ネットワーク
network-lede = このサイトのノードが見守るすべてのノードが、最も古いノードを囲んでいます。線は、あるノードとその祈りを預かるノードを結びます。ノードを選ぶと、そのノードの線が見えます。
network-counts-exact = このサイトのノードが、知っているすべてのノードを一つずつ確かめた数です。
network-counts-estimate = このサイトのノードが、ノード{ $held }個を標本にして推定した数です。
network-graph-label = ノードのグラフ
network-find = 自分のノードを探す
network-find-placeholder = ノードの名前、3331…
network-find-button = 探す
network-zoom = 拡大
network-zoom-out = 縮小
network-zoom-percent = 拡大率（%）
network-zoom-in = 拡大
network-zoom-fit = 全体を表示
network-legend-oldest = 最も古いノード
network-legend-keepers = 祈りを預かる
network-legend-identity = 同じ ID
network-needs-script = グラフには JavaScript が必要です。すべてのノードは下の表にあります。
network-growth-title = 成長
network-growth-joined = その時点までに作られたノード
network-growth-nodes = ノード
network-growth-new = 30日以内の新しいノード
# Under the growth chart, the same numbers as text. $from is a date (YYYY-MM-DD, UTC),
# with the hour (HH:MM UTC) when the chart spans under two days;
# $believers and $praying are numbers or a dash.
network-growth-summary = { $from }から。いまノード{ $nodes }個、最後の記録では信者{ $believers }、いま祈っているノード{ $praying }。
network-growth-summary-nodes = { $from }から。いまノード{ $nodes }個。
network-growth-too-few = エポックが2つ書き留められると、グラフが表示されます。
network-map-title = ノードのある場所
network-map-label = ノードの地図
network-map-note = 点ひとつは、緯度と経度1度の範囲にあるノードです。各ノードが示したアドレスから位置を決め、それより細かくは置きません。Tor の向こうのノードは、玉ねぎのそばにひとつずつ置かれます。
network-map-credit = IP 位置情報: <a href="https://db-ip.com">DB-IP</a>
network-tags-title = ノードが示したこと
network-tags-note = 前のエポックにいたノード{ $counted }個のうち、{ $tagged }個が何かを示しました。「全体」は、それぞれの割合からネットワーク全体の約{ $estimate }個を見積もった数です。
network-tags-quiet = 前のエポックにいたノード{ $counted }個のうち、まだ何かを示したノードはありません。
network-tags-note-whole = 前のエポックにいたノード{ $counted }個のうち、{ $tagged }個が何かを示しました。
network-tags-figures-whole = ノード{ $count }個、{ $share }%
network-tags-affiliation = 所属
network-tags-message = メッセージ
network-tags-affiliation-about = 各ノードが自分で示した所属です。国、番号、またはその両方で、ノードのアドレスは別の国にあることもあります。
network-tags-message-about = 各ノードが選んだひとつの言葉です。
network-tags-none = なし
network-tags-figures = ノード{ $count }個、{ $share }%、全体で約{ $weight }個
network-all-title = すべてのノード
network-join-title = このサイトのノードから参加する
network-join-then = その後 <code>333-nano status</code> で自分のノードの名前がわかるので、上で探せます。
network-tags-alone = 番号なし
