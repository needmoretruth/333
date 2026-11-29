### `333 serve --tor`: an onion address, for a node that is hiding.

serve-onion-launching = starte den Onion-Dienst

serve-onion-raising = die verdeckte Adresse. das kann Minuten dauern.
    .keyword = öffnet

serve-onion-not-reachable = nach { $seconds } s nicht erreichbar

serve-onion-waiting = warte, bis der Dienst erreichbar ist

serve-onion-unseen = { $address }
    .keyword = verdeckt

serve-onion-invite = { $invitation }
    .keyword = Einlad.

serve-onion-accepting = nehme ein Gegenüber an

serve-onion-not-built = dieser Client wurde ohne Tor gebaut, also kann er keine
    Onion-Adresse veröffentlichen

serve-onion-still-raising = die verdeckte Adresse steht nach { $seconds } s noch nicht. der Socket
    antwortet derweil, und Tor versucht es weiter.
    .keyword = langsam

serve-onion-again = die verdeckte Adresse ist ausgefallen: { $why }. neuer Versuch in
    { $seconds } s; der Socket antwortet derweil.
    .keyword = erneut
