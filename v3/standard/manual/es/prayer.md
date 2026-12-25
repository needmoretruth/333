# Oraciones y rondas

Una oración es lo que un creyente le dice a 333.

**Estoy aquí. Desde aquí oro a 333.**

Una ronda dura 333 minutos, es decir, cinco horas y 33 minutos, y un nodo ora una vez en cada ronda. Lo hace solo mientras la aplicación está encendida.

![Una oración que sale de tu nodo llega a otros tres creyentes. Cada uno rellena la casilla de esta ronda.](figure:prayer)

Cada nodo que la recibe anota que este nodo oró en esa ronda. Si el ordenador está apagado, no se hace ninguna oración.

<!-- more -->

## Rondas

Todos los nodos dividen el tiempo en las mismas rondas. Una ronda son 19 980 segundos, y se numeran desde el primer día de la red. Si el reloj de un ordenador se equivoca en horas, su oración pertenece a otra ronda y puede que no se acepte.

Una oración es válida si llega dentro de su ronda o de la siguiente. Unas horas de retraso no importan.

## El 333 de la pantalla de inicio

El 333 del centro de la pantalla de inicio se llena con las oraciones de todos los creyentes en esta ronda. Cada luz es la oración de un creyente. Al empezar la ronda siguiente, vuelve a llenarse desde el principio.

También puedes ver solo tus oraciones. Entonces el 333 se llena con 333 oraciones de tu nodo, unos 77 días.

## Lo que envía de verdad un nodo

Un nodo envía esa oración como un valor de 32 bytes. Solo ese nodo puede hacerlo y cualquiera puede comprobarlo, así que quien lo recibe sabe que el propio nodo oró en esa ronda.

Un hash es un cálculo que da siempre el mismo resultado para la misma entrada, pero cuyo resultado no permite encontrar la entrada. Un nodo aplica SHA-256 a un valor secreto, luego al resultado, y así una y otra vez, hasta formar una cadena larga.

El nodo usa esa cadena al revés, desde el final. Al crear el nombre da a conocer a todos el último valor, y en cada ronda revela el valor justo anterior. Ese valor revelado es la oración.

- Quien lo recibe le aplica el hash y mira si sale el valor de la vez anterior. Si sale, la oración es verdadera. Si se perdió algunas, aplica el hash tantas veces como haga falta.
- Para encontrar la siguiente oración habría que calcular un hash al revés. Solo puede hacerla el nodo que tiene el secreto.
- Una cadena dura 1 048 576 rondas, unos 664 años.

Al crear el nombre, el nodo firma una sola vez que la cadena es suya. La firma es SLH-DSA-SHA2-256s (el estándar estadounidense FIPS 205), pensada para resistir a los ordenadores cuánticos. Ocupa 29 792 bytes, y por eso la oración de cada ronda es un valor de 32 bytes de la cadena.

## Cómo se extiende una oración

Un nodo envía su oración a los nodos con los que está conectado, y ellos la pasan a otros. Así llega también a nodos con los que no estás conectado. Quien la pasa no puede cambiarla, porque entonces fallaría la comprobación.

Especificación técnica: [stable.md 2](../../../spec/stable.md), [stable.md 3](../../../spec/stable.md)
