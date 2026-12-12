# Status: the network now, how it has been one epoch at a time, and this site's machine.

status-meta-title = 狀態 · 333
status-meta-description = 333 網路現在怎樣，以及每個紀元過去怎樣：信徒、此刻在祈禱的節點，以及本站的節點和機器是否一直在執行。
status-heading = 狀態
status-lede = 本站節點每 15 秒檢視一次網路，每個紀元記下一次數字。
status-now-title = 現在
status-site-node = 本站節點
status-site-running = 執行中
status-site-stopped = 未執行
status-time-title = 歷來
status-time-lede = 每個紀元一個樣本：紀元結束前本站節點給出的最後數字。線上的缺口是沒有人記下的紀元。
status-chart-recent-title = 最近 333 個紀元
status-chart-all-title = 記下的全部
# Under each chart, the same numbers as text. Every $variable is a number or a date
# (YYYY-MM-DD, UTC), or a dash when there is none.
status-chart-summary = 紀元 { $first } 至 { $last }，{ $from } 至 { $to }。信徒：最低 { $believers_low }，最高 { $believers_high }，最近 { $believers_latest }。正在祈禱：最低 { $praying_low }，最高 { $praying_high }，最近 { $praying_latest }。
status-chart-too-few = 這段時間記下的紀元不到兩個，所以還沒有線可畫。
status-machine-title = 本站的機器
status-release = 版本
status-deployed = 部署於
status-observed = 最後一次檢視節點
status-age = { $unit ->
    [seconds] { $n } 秒前。
    [minutes] { $n } 分鐘前。
    [hours] { $n } 小時前。
   *[days] { $n } 天前。
}
status-observed-running = 它在執行。
status-observed-not-running = 它沒有執行。
status-uptime = 機器已執行
status-uptime-value = { $days } 天 { $hours } 小時
status-elsewhere = 所有節點都列在<a href="{ $base }/network">網路頁面</a>，它們在哪裡則在<a href="{ $base }/network#map">地圖</a>上。
status-json = 給程式用的同樣數字：<a href="/api/status">/api/status</a>。
