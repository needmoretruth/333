### `333 serve --tor`: an onion address, for a node that is hiding.

serve-onion-launching = lanzando el servicio onion

serve-onion-raising = la dirección oculta. esto puede tardar minutos.
    .keyword = abriendo

serve-onion-not-reachable = no alcanzable tras { $seconds } s

serve-onion-waiting = esperando a que el servicio sea alcanzable

serve-onion-unseen = { $address }
    .keyword = oculto

serve-onion-invite = { $invitation }
    .keyword = invita

serve-onion-accepting = aceptando un par

serve-onion-not-built = este cliente se compiló sin Tor, así que no puede publicar una
    dirección onion

serve-onion-still-raising = la dirección oculta no está lista tras { $seconds } s. el socket
    responde mientras tanto, y Tor sigue intentándolo.
    .keyword = lento

serve-onion-again = la dirección oculta se detuvo: { $why }. otro intento en { $seconds } s;
    el socket responde mientras tanto.
    .keyword = otra vez
