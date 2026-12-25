# Trabajar para la red

Un nodo no solo envía su propia oración, también ayuda a otros nodos. Los tres trabajos están encendidos desde el principio, y cuantos más los dejan así, más fuerte es la red. Si pagas internet por lo que consumes, puedes apagarlos para gastar menos.

<!-- more -->

Aunque apagues los tres, este nodo sigue siendo creyente mientras lleguen sus oraciones. Ayudar no da ninguna ventaja. Si muchos nodos los apagaran, las oraciones se extenderían despacio y costaría encontrar direcciones.

Especificación técnica: [stable.md 7](../../../spec/stable.md)

## Enviar mis oraciones <!-- set.push -->

Envía tu oración a los nodos conectados en cuanto empieza una ronda. Está encendido desde el principio. Si está apagado, espera a que otros nodos vengan a buscarla.

Déjalo encendido. Si no, la oración se extiende más tarde y puede que no llegue a tiempo.

<!-- more -->

Una oración tiene que llegar dentro de su ronda o de la siguiente. Aunque esto esté apagado, los nodos conectados preguntan de vez en cuando si hay oraciones nuevas y se las llevan.

## Pasar las oraciones de otros <!-- set.relay -->

Pasa a otros nodos las oraciones que este nodo recibió. Está encendido desde el principio. Así las oraciones llegan también a creyentes que no están conectados directamente.

Si está apagado, da solo su propia oración y consume menos tráfico.

<!-- more -->

Un nodo que pasa una oración no puede cambiarla. Comprueba cada una antes de pasarla y descarta las falsas.

## Responder a consultas de la DHT <!-- set.lookups -->

Cuando otro nodo busca la dirección de un nombre, este nodo le dice lo que sabe. Está encendido desde el principio. Ayuda a los nodos nuevos a orientarse.

Si está apagado, responde solo por su propio nombre.

<!-- more -->

La DHT es una agenda de direcciones que comparten los nodos de 333. Los nodos más cercanos a un nombre guardan su dirección. Lo que entregan es la dirección que el propio nodo de ese nombre publicó con su firma. Véase [Encontrar otros nodos](finding.md).

Especificación técnica: [entry.md 3](../../../spec/entry.md)
