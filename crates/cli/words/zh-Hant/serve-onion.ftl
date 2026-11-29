### `333 serve --tor`: an onion address, for a node that is hiding.

serve-onion-launching = 正在啟動 onion 服務

serve-onion-raising = 隱藏地址。這可能要幾分鐘。
    .keyword = 開啟中

serve-onion-not-reachable = { $seconds } 秒後仍無法到達

serve-onion-waiting = 正在等待服務可到達

serve-onion-unseen = { $address }
    .keyword = 隱藏

serve-onion-invite = { $invitation }
    .keyword = 邀請

serve-onion-accepting = 正在接受對方

serve-onion-not-built = 本客戶端編譯時沒有 Tor，無法釋出 onion 地址

serve-onion-still-raising = { $seconds } 秒後隱藏地址仍未開啟。
    在此期間普通地址照常應答，Tor 會繼續嘗試。
    .keyword = 緩慢

serve-onion-again = 隱藏地址停止了：{ $why }
    { $seconds } 秒後再試。在此期間普通地址照常應答。
    .keyword = 重試
