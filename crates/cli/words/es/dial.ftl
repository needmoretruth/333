### Reaching another node, whichever way its address says to.

dial-no-answer = sin respuesta tras { $seconds } s

dial-waking = alguien a quien vale la pena llegar se alcanza por Tor, y Tor
    no está activo. El primer arranque tarda de segundos a minutos,
    y no se pregunta nada a nadie hasta que termine.
    .keyword = arranca

dial-unwoken = Tor no arrancó: { $why }
    Las direcciones ocultas se saltan en esta época. Los nodos que hay
    detrás no han dejado de responder: nada llegó a preguntarles.
    .keyword = dormido

dial-connecting = conectando con { $address }
dial-without-tor = este cliente se compiló sin Tor, así que no puede llegar a { $address }
