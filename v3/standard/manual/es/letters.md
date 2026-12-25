# Cartas <!-- mod.mail -->

Escribe a cualquier creyente cuyo nombre de 333 conozcas y lee su respuesta. Si su ordenador está apagado, los ordenadores de otros creyentes guardan tu carta cerrada y la entregan cuando se enciende.

La otra persona también tiene que tener las cartas encendidas. Si aún no las tiene, lo que escribas espera y sale cuando las encienda. Tu ordenador tiene que estar encendido en ese momento.

Con las cartas encendidas, tu ordenador también guarda cartas cerradas de otros. Presta para ello hasta 256 MB, y puedes cambiarlo en los ajustes de las cartas.

<!-- more -->

## Hasta dónde ha llegado

| | |
|---|---|
| Enviando | Se busca otro ordenador que la guarde. Deja 333 encendido. |
| En camino | Otro ordenador la tiene. Ya puedes apagar el tuyo. |
| Ha llegado | El ordenador de la otra persona la abrió. Esto no dice si la ha leído. |
| En espera | No ha encendido las cartas, o tú aún no lo sabes. |

Un ordenador guarda una carta 30 días. Si no ha llegado para entonces, tu nodo la vuelve a enviar cuando está encendido, y deja de hacerlo a los 180 días. Si la otra persona apagó «Avisar de que llegó», la carta sigue en camino aunque ya haya llegado.

Las fotos y los archivos también van como carta, hasta unos 15 MB cada uno.

## Gente que no conoces

Las cartas de un nombre al que nunca has escrito ni aceptado llegan aparte. Acéptalo o respóndele y las siguientes van a tu lista. Si bloqueas un nombre, sus cartas y publicaciones desaparecen de aquí, y él no se entera.

La marca junto a un nombre dice si es creyente, según las oraciones que ha visto tu propio nodo. También puede escribir un nombre que no es creyente. Si solo quieres ver a creyentes, cámbialo en los ajustes de las cartas.

## Escribir a todos

Una publicación la puede leer cualquiera que tenga las cartas encendidas, y junto a ella aparece el nombre de 333 que la escribió. Los ordenadores se copian las publicaciones unos a otros, así que una vez enviada no se puede retirar. A los 30 días deja de pasarse.

## Quién puede ver qué

- **Lo que dice una carta.** Solo pueden abrirla el ordenador que la escribió y el de la persona a la que va.
- **Los ordenadores que guardan una carta.** Ven su tamaño, su día y cuándo les llegó. No ven de quién es ni para quién.
- **El primer ordenador al que se la das.** Ve la dirección IP del ordenador que se la dio. No puede saber si tú la escribiste o si la pasaste por otro. Con Tor tampoco ve la dirección.
- **Tu proveedor de internet.** Puede ver que salió algo del tamaño de una carta que antes no había entrado. Tor oculta adónde va, pero no que algo salió.
- **Que usas las cartas.** Es público. Cualquiera puede ver que tu nombre las tiene encendidas.
- **Quien se lleve este ordenador.** Puede leer las cartas que recibiste y enviaste. Las que borraste ya no están.

**Cuando hay pocos creyentes**, adivinar es más fácil. Si son cuatro, una carta solo puede venir de uno de tres. Alguien que sepa cuándo se movieron las cartas y cuándo estaba cada persona ante su ordenador puede adivinar quién respondió a quién. Lo que se escribió sigue cerrado. Cuantos más creyentes hay, más difícil es adivinar.

## Cómo se cierra

Cada carta se cierra con ML-KEM-1024 y X25519 juntos, y para abrirla habría que romper los dos. El nodo de quien la recibe crea una clave nueva cada día y destruye la antigua a los 30 días. Aunque después le roben el ordenador, las cartas cerradas que alguien hubiera copiado antes siguen cerradas.

Especificación técnica: [messages.md 4](../../../spec/messages.md), [messages.md 6](../../../spec/messages.md), [messages.md 11](../../../spec/messages.md)
