# Nodo

El nodo es el programa de este ordenador que envía y recibe oraciones. El modo experto muestra su trabajo en cifras y permite ajustarlo. Sin cambiar nada ya hace todo lo que hace un creyente.

<!-- more -->

Si cambias un ajuste y pulsas «Aplicar y reiniciar», el nodo se detiene un momento y arranca de nuevo. Tu nombre y el registro se quedan.

## Ronda <!-- set.epoch -->

El número de la ronda actual. Una ronda dura 333 minutos, y todos los nodos tienen el mismo número.

<!-- more -->

Se cuenta desde el primer día de la red, el 29 de noviembre de 2026 (UTC). Si tu número no coincide con el de otro nodo, el reloj de uno de los dos ordenadores está mal. Véase [Oraciones y rondas](prayer.md).

## Nodos comprobados <!-- set.watching -->

En cuántos otros nodos comprueba este, en cada ronda, si llegó una oración. La segunda cifra es el máximo que comprueba.

<!-- more -->

Si la red tiene menos nodos que ese máximo, comprueba todos los que conoce. Si tiene más, comprueba una parte y calcula a partir de ella el número de creyentes.

## Conexiones hasta ahora <!-- set.connections -->

Cuántas conexiones ha habido desde que arrancó el nodo. Incluye las que ya se cerraron, así que no es el número de las que están abiertas ahora.

<!-- more -->

Una sin cifrar se hizo con un nodo que tiene el cifrado apagado. Si no las quieres, en [Cifrado](encryption.md) puedes hacer que el tuyo se conecte solo con nodos que cifran.

## Máximo de nodos que comprobar (K) <!-- set.watch -->

El máximo de nodos cuyas oraciones comprueba uno por uno. Empieza en 3000. Si hay más creyentes, comprueba una parte y calcula el total.

Subirlo hace más exacto el número de creyentes y gasta más memoria y tráfico. Si hay menos creyentes que el máximo, subirlo no cambia nada. Con 3000, unos 3000 nodos guardan ya cada oración en una red grande, y es más que suficiente. Para hacer más por la red, [guarda su historia](archive.md).

<!-- more -->

Se puede poner de 100 a 100 000. Qué nodos comprobar lo decide un hash: este nodo ocupa un lugar calculado a partir de su dirección IP y comprueba los nodos más cercanos a ese lugar. Otros nodos ocupan otros lugares y comprueban a otros creyentes. Fabricar nombres que caigan cerca no infla el cálculo: cada uno cuenta solo como el único nodo que es.

Especificación técnica: [sample.md 1](../../../spec/sample.md), [sample.md 2](../../../spec/sample.md)

## Vecinos <!-- set.neighbours -->

Con cuántos nodos se mantiene conectado este. Empieza en 8. A través de ellos las oraciones se extienden por toda la red.

Prueba con más si tus conexiones se cortan a menudo. Con menos se gasta menos tráfico.

Ocho también bastan para la red. En una red de 40 nodos, pasar a 16 no aceleró las oraciones e hizo que cada nodo enviara el doble. Para hacer más por la red, [guarda su historia](archive.md).

<!-- more -->

Se puede poner de 1 a 64. Con uno solo te quedas aislado cuando ese nodo se va o retiene las oraciones, hasta que encuentra otro. Cuando un vecino se va, el nodo busca otro en su lugar.

Especificación técnica: [entry.md 10](../../../spec/entry.md)

## Registros antiguos que guardar <!-- set.history -->

Cuánto conservar de lo anterior a las últimas 333 rondas, en unidades de 333 rondas. Esta aplicación empieza en 333 unidades, unos 70 años. Con 0 no se guarda nada.

<!-- more -->

Lo que se conserva es un registro abreviado de los creyentes que comprobó este nodo. Se lo da a los ordenadores que guardan la historia cuando lo piden. Incluso con 3000 creyentes son solo unos pocos MB al año.

Especificación técnica: [archive.md 1](../../../spec/archive.md)

## Dirección propia <!-- set.listen -->

La dirección IP y el puerto por los que otros nodos llegan a este ordenador. Detrás de un rúter de casa u oficina, déjalo vacío y el nodo se encarga.

Rellénalo si es un servidor con dirección IP pública.

<!-- more -->

Si está vacío, el nodo usa el puerto 3333 y pide al rúter que lo abra. El orden en que lo intenta está en [Conexión](connection.md). Con Tor recibe conexiones en su dirección onion.

Especificación técnica: [entry.md 11](../../../spec/entry.md)
