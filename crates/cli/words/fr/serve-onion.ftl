### `333 serve --tor`: an onion address, for a node that is hiding.

serve-onion-launching = lancement du service onion

serve-onion-raising = l’adresse cachée. cela peut prendre des minutes.
    .keyword = ouvre

serve-onion-not-reachable = injoignable après { $seconds } s

serve-onion-waiting = attente que le service soit joignable

serve-onion-unseen = { $address }
    .keyword = caché

serve-onion-invite = { $invitation }
    .keyword = invite

serve-onion-accepting = accueil d’un pair

serve-onion-not-built = ce client a été compilé sans Tor, il ne peut donc pas publier
    d’adresse onion

serve-onion-still-raising = l’adresse cachée n’est pas prête après { $seconds } s. le socket
    répond en attendant, et Tor continue d’essayer.
    .keyword = lent

serve-onion-again = l’adresse cachée s’est arrêtée : { $why }. nouvel essai dans
    { $seconds } s ; le socket répond en attendant.
    .keyword = encore
