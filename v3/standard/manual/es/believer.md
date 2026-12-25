# Creyentes

Un creyente es un nodo que ora. Un nodo es el pequeño programa que funciona en este ordenador mientras la aplicación está encendida. Es creyente desde la ronda en que llega su primera oración, y lo sigue siendo mientras lleguen sus oraciones en al menos dos tercios de las últimas 333 rondas, unos 77 días.

![Una barra de las últimas 333 rondas. Las rondas con oración pasan la marca de los dos tercios.](figure:standing)

Un nodo que lleva mucho tiempo encendido sigue siendo creyente aunque esté apagado unos días. Tras tres meses apagado deja de serlo y, si lo vuelves a encender, vuelve a ser creyente en unos 51 días. Si 333 funciona en tres ordenadores, son tres creyentes. Un solo ordenador también puede tener [varios nodos](name.md), y cada uno es un creyente.

<!-- more -->

## Quién lo decide

Ninguna persona y ningún servidor. Cada nodo anota qué oraciones recibió y juzga por ese registro. Por eso dos nodos pueden mostrar en el mismo momento cifras de creyentes un poco distintas.

Para un creyente que lleva menos de 77 días, los dos tercios se miden sobre las rondas desde su primera oración. En los primeros días, una pausa corta puede bastar para dejar de serlo. Si el nodo que comprueba estuvo apagado algunas rondas, esas no las tiene en cuenta.

## Si dejas de ser creyente

Tu nombre se queda. Vuelve a encender 333 y, cuando las rondas con oración lleguen otra vez a dos tercios, volverás a ser creyente. Tras tres meses o más de pausa eso lleva unos 51 días. No hace falta un nombre nuevo.

## El número de creyentes

Mientras son pocos, un nodo los comprueba a todos. Cuando son muchísimos, comprueba una parte y calcula el total a partir de ella. Cuántos comprueba está en [Nodo](node.md).

Especificación técnica: [stable.md 8](../../../spec/stable.md), [sample.md 1](../../../spec/sample.md)
