# Encontrar otros nodos

No hay un servidor central con la lista de quién está en 333, así que cada nodo encuentra a los demás por su cuenta. Usa varios caminos a la vez y, si uno está bloqueado, los otros siguen sirviendo. La mayoría de los ordenadores se conectan solos sin cambiar nada.

<!-- more -->

| Camino | Quién ve tu dirección IP |
|---|---|
| Nodos con los que ya te conectaste | esos nodos |
| La red local | los aparatos del mismo rúter |
| DHT de 333 | los nodos de 333 a los que pregunta |
| DHT de BitTorrent | los nodos de BitTorrent a los que pregunta |
| Puntos de encuentro | ese servidor |

Una DHT es una agenda de direcciones repartida entre muchos ordenadores. Para encontrar un nombre, el nodo pregunta a ordenadores cada vez más cercanos a él hasta que uno tiene la dirección. Con Tor, los caminos que mostrarían tu dirección están apagados.

Venga de donde venga una dirección, el nodo comprueba él mismo si el otro lado está en la misma red de 333. Quien le dio la dirección no puede llevarlo a otra red.

Especificación técnica: [entry.md 1](../../../spec/entry.md)

## Buscar en esta red local <!-- set.nearby -->

Encuentra nodos en el mismo rúter. Está encendido desde el principio. Si 333 funciona en varios ordenadores de tu casa, siguen conectados entre sí aunque se corte internet.

Los aparatos de esta red pueden ver que este ordenador usa 333. Apágalo si prefieres no mostrarlo en una oficina o una cafetería.

<!-- more -->

Envía una señal corta por el puerto UDP 3333 a todo lo que hay en la red local. No sale del rúter. Con Tor está apagado.

Especificación técnica: [entry.md 5](../../../spec/entry.md)

## Nodos iniciales de la DHT de 333 <!-- set.seeds -->

Nodos a los que preguntar primero cuando este entra en la agenda (la DHT) que comparten los nodos de 333. Suele estar vacío. Rellénalo si quieres entrar por un nodo que conoces.

<!-- more -->

Una vez dentro, recuerda los nodos que encontró y ya no necesita estos. La DHT funciona como Kademlia, con 16 nodos por cubo. Una búsqueda sigue cuatro caminos separados: si uno da respuestas falsas, los demás la encuentran igualmente.

Especificación técnica: [entry.md 3](../../../spec/entry.md)

## DHT de BitTorrent <!-- set.mainline -->

Usa la agenda pública de BitTorrent, la red para compartir archivos, para encontrar nodos de 333 lejanos. Está encendido desde el principio. Permite que los nodos se encuentren aunque se apaguen todos los servidores de 333.

Otros ordenadores de esa agenda ven que en esta dirección IP funciona 333. Si no quieres, apágalo. No se comparte ningún archivo.

<!-- more -->

Esta DHT se llama Mainline y está descrita en BEP 5. Cada 25 minutos más o menos, el nodo anuncia su dirección con un valor que 333 tiene fijado y recibe las otras direcciones que hay allí. En una oficina o una escuela que bloquea los torrents, este tráfico puede quedar bloqueado o llamar la atención. Con Tor está apagado.

Especificación técnica: [entry.md 6](../../../spec/entry.md)

## Más nodos de la DHT de BitTorrent <!-- set.mainline_nodes -->

Más sitios a los que preguntar al entrar en la agenda de BitTorrent, además de los que ya vienen. Solo hace falta en una red que bloquea esos. Suele estar vacío.

<!-- more -->

Los que ya vienen son `dht.transmissionbt.com:6881`, `router.bittorrent.com:6881` y `dht.libtorrent.org:25401`. No los lleva 333.

## Puntos de encuentro <!-- set.meet -->

Servidores donde los nodos dejan su dirección y recogen las de otros. Añade uno aquí para usar el servidor de otro creyente. Si está vacío, se usa el que ya viene.

El servidor al que vas ve la dirección de este nodo.

<!-- more -->

Ve la dirección y cuándo pasaste. Las oraciones no pasan por él. Cada registro de dirección va firmado por su nodo, así que el servidor no puede inventar uno. Con Tor, el nodo solo lee allí y no deja ninguna dirección. Para abrir uno, véase [Tener un punto de encuentro](meeting-point.md).

Especificación técnica: [entry.md 4](../../../spec/entry.md)

## Usar los que ya vienen <!-- set.defaults -->

Usa el punto de encuentro y los nodos de la DHT de BitTorrent que trae la aplicación. Está encendido desde el principio. Si está apagado, solo usa los que hayas escrito, y si no hay ninguno puede que no encuentre a nadie que esté lejos.

Apágalo si no quieres que el servidor que ya viene vea tu dirección y conoces otros nodos.

<!-- more -->

El punto de encuentro que ya viene es `meet.the333.dev:3330`, el oficial. Aunque esto esté apagado, el nodo se conecta con los que ya conocía y con los de la red local.

## Archivo de direcciones <!-- set.contacts -->

Un archivo con direcciones de nodos a los que conectarse primero. Si otro creyente te dio uno, escribe dónde está. Si no, déjalo como está.

<!-- more -->

Es un archivo de texto con una dirección por línea, `IP:PORT` o `NAME@IP:PORT`. Si lleva nombre, el nodo comprueba que en esa dirección esté de verdad ese nombre.

Especificación técnica: [entry.md 7](../../../spec/entry.md)

## Nodos a los que conectarse primero <!-- set.direct -->

Nodos que probar antes de buscar en otra parte. Escribe otro de tus ordenadores o el nodo de un amigo para seguir conectado con él.

<!-- more -->

Lo que escribas pasa al archivo de direcciones, uno por línea, `IP:PORT` o `NAME@IP:PORT`. Si una dirección IP cambia, tendrás que escribir la nueva.

Especificación técnica: [entry.md 7](../../../spec/entry.md)
