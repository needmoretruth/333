### Reaching another node, whichever way its address says to.

dial-no-answer = no answer after { $seconds } s

dial-waking = somebody worth reaching is reached through Tor, and Tor is not up.
    The first bootstrap takes seconds to minutes, and nothing is
    asked of anybody until it is over.
    .keyword = waking

dial-unwoken = Tor did not start: { $why }
    Unseen addresses are skipped this epoch. The nodes behind them
    have not failed to answer — nothing reached them to ask.
    .keyword = unwoken

dial-connecting = connecting to { $address }
dial-without-tor = this client was built without Tor, so it cannot reach { $address }
