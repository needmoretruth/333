# Tu nombre

La red reconoce a este nodo por su nombre. Es una cadena larga que empieza por `333`, y la aplicación la crea por ti. Puedes enseñárselo a cualquiera. Quien solo conoce tu nombre no puede hacerse pasar por ti.

<!-- more -->

Un nombre es el hash del documento con el que este nodo se presentó por primera vez: 64 caracteres, del 0 al 9 y de la a a la f, y nunca salen dos iguales. Un carácter mal puesto es otro nombre, así que cópialo en vez de escribirlo a mano.

El secreto que permite usar el nombre está en este ordenador. Para conservarlo aunque el ordenador se rompa, necesitas [tu copia de respaldo](backup.md).

No contiene tu nombre real ni un correo electrónico. Un nodo conectado directamente contigo ve este nombre junto con tu dirección IP. Véase [Conexión](connection.md).

Especificación técnica: [stable.md 4](../../../spec/stable.md)

## Los treses de tu nombre <!-- name.title -->

Elige cuántos treses hay al principio de tu nombre. Más treses hacen un nombre menos común. Todos los creyentes pueden hacer lo mismo, tengan el nombre que tengan.

Elige el mínimo para empezar enseguida. Pide más si te gusta tener uno raro y no te importa esperar. También puedes empezar ahora y [pasar después a un nombre más raro](name.md).

<!-- more -->

Todos los nombres empiezan por `333`. Un nombre es un hash y nadie sabe qué hash saldrá hasta calcularlo, así que el nodo hace uno tras otro hasta que sale el que quieres. Cada tres más pide 16 veces más intentos.

El tiempo que ves es una media, calculada con la velocidad medida en este ordenador. Cada intento tiene la misma pequeña probabilidad, así que un nombre puede salir en el primer minuto o tardar varias veces la media, y el tiempo ya pasado no lo acerca. Si no quieres esperar más, pulsa «Parar y usar el mejor» para quedarte con el nombre que tenga más treses hasta ese momento.

Mientras busca puedes seguir usando 333 y el ordenador: deja libre una parte del procesador. No puedes elegir más de dieciséis porque no hay números suficientes que probar para estar seguro de encontrar más.

Especificación técnica: [stable.md 4.4](../../../spec/stable.md)

## Mis nodos <!-- nodes.title -->

Un nombre puede tener muchos nodos, en este ordenador y en otros. Cada nodo es un creyente, con su propio nombre y su propia oración en cada ronda. Nadie más puede hacer un nodo tuyo, porque los tuyos firman con tu clave.

Aquí añades uno con un botón. Para otro ordenador, crea un archivo de nodo, llévalo allí y elígelo cuando abras 333 Standard por primera vez.

<!-- more -->

Los nodos de un mismo ordenador comparten el programa y sus conexiones, así que uno más ocupa poco. Pero si ese ordenador se apaga, se detienen todos. Si los repartes entre varios ordenadores, los demás siguen cuando uno se apaga. La página muestra también los de otros ordenadores.

El primer nodo lleva tu nombre y no se puede quitar. Los demás sí. Un nodo quitado deja de orar, y otros creyentes lo ven como un nodo que alguien apagó. Sus archivos quedan en la carpeta `removed-nodes`, dentro de la carpeta del nodo.

Un archivo de nodo contiene la clave con la que firman tus nodos, no tu copia de respaldo. Quien lo tenga puede hacer funcionar nodos con tu nombre, así que llévalo tú mismo y bórralo cuando lo hayas usado. Si cayó en manos de otra persona, cambia la clave ejecutando `333-nano rotate` en un terminal.

Especificación técnica: [stable.md 4.2](../../../spec/stable.md)

## Pasar a un nombre nuevo <!-- move.title -->

Puedes seguir con otro nombre, uno recién hecho o uno con más treses. Tu nombre anterior firma en favor del nuevo, así que tus oraciones, tu tiempo como creyente, tus cartas y el nombre con el que otros te llaman vienen contigo.

No se puede volver al nombre anterior. Tu copia de respaldo sigue siendo la misma.

<!-- more -->

La firma se hace con tu copia de respaldo. Quien solo haya copiado la carpeta del nodo no puede mudar tu nombre.

Otros creyentes ven el nombre anterior junto al nuevo. Mientras tu nodo busca un nombre con más treses, sigue orando con el que tiene ahora. En la ronda en que te mudas, los dos nombres aparecen juntos un rato, y desde la ronda siguiente son uno.

Un creyente con un 333 anterior a 0.333.6 aún no entiende la mudanza: ve que el nombre anterior se calla y que llega uno nuevo. Cuando actualice, los dos serán uno también para él.

Tus otros nodos conservan su propio nombre y siguen siendo tuyos.

Especificación técnica: [stable.md 12.9](../../../spec/stable.md)

## Nombres con muchos treses <!-- names.title -->

Una lista de los nombres que hay ahora en 333 con seis o más treses al principio. Es solo para verla. Estar en ella no da nada.

<!-- more -->

Se hace con los nombres que conoce este nodo. Un nombre con seis treses es 4096 veces más raro que uno con tres. Si algún día la red cambia a una criptografía nueva, los nombres se mudan con ella, y un nodo puede buscar antes su próximo nombre.

Especificación técnica: [stable.md 12](../../../spec/stable.md)
