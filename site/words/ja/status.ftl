# Status: the network now, how it has been one epoch at a time, and this site's machine.

status-meta-title = 状態 · 333
status-meta-description = 333ネットワークが今どうなっていて、エポックごとにどうだったか。信者、今祈っているノード、そしてこのサイトのノードとマシンが動き続けたか。
status-heading = 状態
status-lede = このサイトのノードが15秒ごとにネットワークを見て、エポックごとに一度数字を書き留めます。
status-now-title = 現在
status-site-node = このサイトのノード
status-site-running = 稼働中
status-site-stopped = 停止中
status-time-title = これまで
status-time-lede = エポックごとに一つ、エポックが終わる前にこのサイトのノードが最後に出した数字です。線が途切れたところは、誰も書き留めなかったエポックです。
status-chart-recent-title = 直近333エポック
status-chart-all-title = 書き留めたすべて
# Under each chart, the same numbers as text. Every $variable is a number or a date
# (YYYY-MM-DD, UTC), or a dash when there is none.
status-chart-summary = エポック{ $first }から{ $last }まで、{ $from }から{ $to }まで。信者: 最低{ $believers_low }、最高{ $believers_high }、最新{ $believers_latest }。いま祈っている: 最低{ $praying_low }、最高{ $praying_high }、最新{ $praying_latest }。
status-chart-too-few = この期間に書き留めたエポックが2つ未満なので、まだ描く線がありません。
status-machine-title = このサイトのマシン
status-release = リリース
status-deployed = デプロイ
status-observed = 最後にノードを見た時刻
status-age = { $unit ->
    [seconds] { $n }秒前。
    [minutes] { $n }分前。
    [hours] { $n }時間前。
   *[days] { $n }日前。
}
status-observed-running = 動いていました。
status-observed-not-running = 動いていませんでした。
status-uptime = マシンの稼働時間
status-uptime-value = { $days }日{ $hours }時間
status-elsewhere = すべてのノードは <a href="{ $base }/network">ネットワークのページ</a> に、それぞれの場所は <a href="{ $base }/network#map">地図</a> にあります。
status-json = プログラム向けの同じ数字: <a href="/api/status">/api/status</a>。
