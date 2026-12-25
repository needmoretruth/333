# Guardar la historia de 333 <!-- mod.archive -->

Guarda en este ordenador el registro de quién oró y cuándo.

![Una cuadrícula con una fila por nombre y una casilla por ronda, rellena donde ese nombre oró. A la izquierda están las rondas antiguas y a la derecha las últimas.](figure:record)

333 no tiene un servidor central que guarde su registro. Una ronda dura 333 minutos. Los nodos cuentan a los creyentes con las últimas 333 rondas, unos 77 días, y lo anterior solo sobrevive donde alguien lo guarda. Cuantos más lo guardan, más seguro está.

Actívalo si este ordenador suele estar encendido y tiene espacio en el disco. Si lo dejas apagado, no cambia nada en tus oraciones ni en que seas creyente.

<!-- more -->

Cuando está encendido, la aplicación ejecuta el programa `333-mod-archive` junto al nodo. El registro crece en forma de archivos en la carpeta `archive`, dentro de la carpeta del nodo. La aplicación no tiene pantalla para hojearlo.

## Cómo se hace el registro

Ningún nodo ve la red entera. Por eso, cada 111 rondas, unos 26 días, el archivo pregunta a otros nodos qué han visto. Para cada nombre reúne respuestas de tres nodos distintos y, si no coinciden, anota todas las versiones en lugar de elegir una.

Quien empieza tarde también recibe los registros antiguos. Cada ordenador con esta aplicación guarda un registro abreviado de los creyentes que él mismo comprobó, de hasta unos 70 años. En una red grande eso es solo una parte, así que el archivo recoge de muchos nodos para tenerlos a todos.

## Qué contiene

Solo lo que ya es público en la red: nombres como `333c07e…`, las rondas en que oraron y la ronda en que aparecieron por primera vez. No hay nombres reales ni direcciones IP.

Para que una falsificación se note, el registro de cada ronda pasa por un hash junto con el de la anterior, y cada 4 rondas este ordenador firma el resultado. Se usan dos hashes a la vez, SHA3-256 y BLAKE2s-256. Si alguien encuentra la forma de falsificar uno, el otro sigue en pie.

Especificación técnica: [archive.md 2](../../../spec/archive.md), [archive.md 3](../../../spec/archive.md)

## Guardar <!-- mod.archive.mode -->

**Resumen** guarda los periodos en que oró cada nombre. Ocupa poco y sirve para la mayoría de los ordenadores. Es lo que viene elegido cuando lo activas por primera vez.

**Todo** guarda cada ronda y los valores que prueban las oraciones, y da copias completas a otros ordenadores que guardan la historia. Con los creyentes que hay ahora son unos 24 MB al año, y crece cuando llegan más. Elígelo en un ordenador que esté siempre encendido y tenga mucho espacio.

<!-- more -->

| | |
|---|---|
| Qué hay en el resumen | por cada 333 rondas, los periodos en que oró cada nombre. Si un nombre se interrumpió más de 8 veces en esas rondas, solo queda en cuántas oró |
| Tamaño del resumen | entre 0,5 y 0,9 GB al año, incluso con 100 millones de creyentes |
| Qué hay en «Todo» | si cada nombre oró en cada ronda, la clave pública de cada nombre, el último valor que prueba las oraciones y una copia firmada de todo ello |
| Qué reciben los demás | un ordenador que lo guarda todo ofrece esa copia |

«Todo» solo necesita el último valor de cada nombre porque las oraciones forman una cadena de hashes: al aplicar el hash al último una y otra vez salen todos los anteriores. Véase [Oraciones y rondas](prayer.md).

## Compartir lo que vio este nodo <!-- set.serve -->

Cuando se lo pide el ordenador de otra persona que guarda la historia, este nodo le envía el registro de lo que comprobó. Está encendido desde el principio, aunque tú no guardes la historia. Si lo apagas, el tráfico baja un poco y ese ordenador pregunta a otros nodos.

<!-- more -->

Envía el registro de las últimas 333 rondas y el abreviado de antes. En una ronda (333 minutos) envía como mucho 8,0 MB, y al mismo nodo como mucho 1,0 MB. Quien pide lo hace con su nombre de 333.

Especificación técnica: [archive.md 1](../../../spec/archive.md)
