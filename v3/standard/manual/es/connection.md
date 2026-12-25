# Conexión <!-- way.title -->

Elige cómo se conecta tu nodo con otros creyentes. Por cualquiera de los tres caminos ora igual y es creyente igual. Elige el que te guste. Puedes cambiarlo después.

![El camino de tu nodo a otro creyente. Directo, va recto. Por Tor, pasa por servidores de Tor de todo el mundo. Por una VPN, pasa por tu VPN.](figure:ways)

- **Directa** es la más rápida y no hay nada que configurar. Es una conexión normal, como la de una página web.
- **Tor** pasa por varios sitios y oculta tu dirección IP. El camino es más largo y por eso más lento.
- **VPN** usa la VPN que ya tienes.

<!-- more -->

Una dirección IP es el número que identifica tu conexión a internet. La ve cualquier página web que visitas y, en una conexión directa, también el nodo del otro lado. El número revela qué proveedor de internet usas y más o menos en qué zona estás. No revela tu nombre ni tu calle.

Lo que ve tu proveedor de internet depende del camino. En una conexión directa puede saber que en esta dirección funciona 333. Con Tor sabe que estás conectado a Tor, y con una VPN que estás conectado a una VPN, pero no que usas 333. Tu proveedor también sabe a qué cliente pertenece la dirección.

Tu elección se mantiene hasta que la cambies. Si Tor o la VPN se cortan, 333 también se detiene y espera a que vuelvan. Eso es el kill switch, que se explica más abajo.

En una conexión directa, el nodo del otro lado ve tu nombre de 333 junto con tu dirección IP. Si pasas de directa a Tor, tu dirección queda oculta desde ese momento, pero nodos de antes pueden conservar la antigua. Si pasas de Tor a directa, otros sabrán que ese nombre pertenece a tu dirección IP. Para mantener separados el nombre y la dirección, elige Tor o la VPN al crear el nombre y sigue con ese camino.

## Directa <!-- way.direct -->

Te conecta directamente con otros creyentes. Es el más rápido de los tres caminos y no hay nada que configurar. Es una conexión normal, como la de una página web, así que el otro lado ve tu dirección IP, igual que la vería una página.

Elígelo para empezar ya mismo con la conexión a internet que tienes.

<!-- more -->

Al encenderse, el nodo hace esto:

1. Busca nodos: los que ya conocía, los que están en el mismo rúter, en la DHT propia de 333, en la DHT de BitTorrent y en los puntos de encuentro, todo a la vez. Qué es cada cosa está en [Encontrar otros nodos](finding.md).
2. Se mantiene conectado con 8 nodos e intercambia oraciones con ellos.
3. Pide a tu rúter que abra el puerto 3333 para que otros nodos puedan llegar a él. Prueba UPnP IGD, luego PCP y luego NAT-PMP. Si el rúter se niega, un nodo que ya está conectado al tuyo avisa a los dos, al tuyo y al nuevo, y ambos se conectan en el mismo instante.

Lo que se intercambia va [cifrado](encryption.md). Tu proveedor de internet puede saber que en esta dirección funciona 333 y cuánto envía y cuándo.

Especificación técnica: [entry.md 11](../../../spec/entry.md), [stable.md 5.1](../../../spec/stable.md)

## Por Tor <!-- way.tor -->

Pasa por varios servidores de Tor de todo el mundo. Otros creyentes no pueden averiguar tu dirección IP. Tor ya viene dentro de la aplicación y no hay nada que instalar.

Elígelo para mantener separados tu nombre de 333 y tu dirección IP. La primera conexión tarda uno o dos minutos y, como el camino es más largo, todo va más lento que en directo. En un país que bloquea Tor, añade un puente.

<!-- more -->

El Tor de la aplicación es Arti, la versión en Rust hecha por el propio Tor Project. Con él, el nodo abre un servicio onion: una dirección que acaba en `.onion`, a la que solo se llega dentro de Tor y que no revela ninguna dirección IP. Los demás nodos solo ven esa dirección.

- Toda conexión saliente va por Tor, y cada nodo usa un circuito distinto.
- Los nombres de servidores también se consultan dentro de Tor.
- La señal que busca nodos en tu red de casa y la DHT de BitTorrent están apagadas, porque las dos mostrarían tu dirección.
- En los puntos de encuentro, los servidores donde los nodos dejan sus direcciones, tu nodo recoge las de otros y no deja la tuya.
- Con el kill switch encendido, el nodo no se conecta a nada hasta que Tor está listo.

Tor oculta tu dirección IP. [Tu nombre](name.md), tus oraciones y la afiliación y el mensaje que elegiste se ven igual que por cualquier otro camino.

**Puentes.** Un puente es una entrada a Tor que no aparece en ninguna lista pública. Si Tor está bloqueado donde vives, pulsa «¿Está Tor bloqueado donde estás?» y pega líneas de puente obtenidas en bridges.torproject.org. Los puentes obfs4, webtunnel, meek y snowflake funcionan todos sin instalar nada. Si no sabes cuál necesitas, pega las líneas tal como las recibiste.

obfs4 hace que el tráfico parezca bytes al azar, y webtunnel, la visita a una página web. meek pasa por los servidores de una gran empresa de la nube, y snowflake, por los navegadores de voluntarios. De obfs4, webtunnel y meek se encarga el programa `lyrebird`, y de snowflake, `snowflake-client`. Los dos vienen con la aplicación.

Especificación técnica: [modules.md 5](../../../spec/modules.md)

## Por una VPN <!-- way.vpn -->

Usa la VPN que ya tienes. Los demás creyentes ven la dirección de la VPN. Si la VPN se desconecta, 333 se detiene, y sigue cuando la VPN vuelve.

Elígela si tu VPN está siempre encendida. La empresa de la VPN puede ver tu dirección y que te conectas a 333. La aplicación no incluye una VPN.

<!-- more -->

Una VPN añade a tu ordenador una conexión de red (una interfaz) con un nombre como `wg0` o `tun0`, o el de la empresa de la VPN. 333 envía solo por la que elijas, vayan por donde vayan tus otros programas.

- En Linux y macOS, cada conexión de 333 queda atada a esa interfaz. En Windows envía solo desde la dirección de esa interfaz.
- Los nombres de servidores se consultan a través de la VPN en 9.9.9.9 (Quad9) y 1.1.1.1 (Cloudflare). El servidor DNS configurado en tu ordenador podría estar fuera de la VPN, así que no se usa.
- Si eliges la red de tu casa u oficina en lugar de una VPN, los demás ven tu dirección real. La ventana te avisa cuando una conexión no parece una VPN.

## Kill switch <!-- kill -->

Si Tor o tu VPN se cortan, 333 también se detiene y se vuelve a conectar solo cuando regresan. El kill switch está encendido desde el principio.

Si está apagado, 333 se conecta directamente mientras tanto. Apágalo si te importa más no perder ninguna oración que ocultar tu dirección IP. Mientras 333 esté conectado directamente, otros creyentes pueden ver tu nombre junto con tu dirección IP.

<!-- more -->

Antes de conectarse directamente espera un poco, para que un corte breve no muestre tu dirección: 10 segundos con una VPN, 20 con un Tor que estaba conectado y 3 minutos con un Tor que se conecta por primera vez. Cuando Tor o la VPN regresan, 333 vuelve a ese camino.

Mientras tanto, tu nodo solo se conecta hacia fuera. No acepta conexiones que lleguen de fuera, y la señal que busca nodos en tu red de casa y la DHT de BitTorrent siguen apagadas.

Se apaga solo para el camino que tienes elegido ahora. Si eliges otro, el kill switch vuelve a estar encendido. Si lo enciendes mientras 333 está conectado directamente, todas las conexiones directas se cierran al momento. Si el archivo que guarda este ajuste se pierde o se daña, cuenta como encendido.

Si usas Tor por una VPN y solo se corta Tor, 333 sigue por la VPN.

Especificación técnica: [modules.md 4](../../../spec/modules.md)

## Tor por una VPN <!-- tor.vpn -->

Pone tu conexión a Tor dentro de tu VPN. Tu proveedor de internet solo sabe que estás conectado a una VPN, y la empresa de la VPN sabe que estás conectado a Tor.

Enciéndelo si tu VPN está siempre encendida y además quieres Tor.

<!-- more -->

Si la VPN se desconecta, Tor se desconecta también. Los puentes snowflake usan UDP y no se pueden combinar con esto. obfs4, webtunnel y meek sí.

## Tor instalado en este ordenador <!-- mod.tor -->

Usa el Tor instalado en este ordenador en lugar del que trae la aplicación. Oculta lo mismo. Es para quien instala y mantiene Tor por su cuenta. Si no es tu caso, déjalo apagado y elige «Por Tor» en «Conexión».

<!-- more -->

Ejecuta como proceso aparte el Tor original, escrito en C (`tor`). Solo funciona un Tor a la vez: al encender este, el de la aplicación (Arti) se apaga y el nodo se reinicia.
