### `333 serve --tor`: an onion address, for a node that is hiding.

serve-onion-launching = onion サービスを起動中

serve-onion-raising = 隠れたアドレス。数分かかることがあります。
    .keyword = 開設中

serve-onion-not-reachable = { $seconds } 秒たっても届きません

serve-onion-waiting = サービスに届くようになるのを待っています

serve-onion-unseen = { $address }
    .keyword = 不可視

serve-onion-invite = { $invitation }
    .keyword = 招待状

serve-onion-accepting = 相手を受け入れています

serve-onion-not-built = このクライアントは Tor なしでビルドされたので、onion アドレスを
    公開できません

serve-onion-still-raising = { $seconds } 秒たっても隠れたアドレスが開きません。その間も
    普通のアドレスで応答し、Tor は試し続けます。
    .keyword = 遅延

serve-onion-again = 隠れたアドレスが止まりました: { $why }
    { $seconds } 秒後にもう一度試します。
    その間も普通のアドレスで応答します。
    .keyword = 再試行
