# Tener un punto de encuentro <!-- mod.meet -->

Abre en este ordenador un servidor que ayuda a los nodos nuevos a encontrar a otros. Los nodos pasan por él, dejan su dirección y se llevan las de los demás.

Es para quien tiene un servidor siempre encendido y quiere que 333 dependa menos de uno solo. No hace falta para ser creyente. La dirección del servidor es pública, y el servidor ve la de cada nodo que pasa.

<!-- more -->

## Abrir uno

Necesitas una dirección IP fija y un puerto accesible desde fuera. Va mejor un servidor alquilado que un ordenador detrás del rúter de casa. La dirección se pone en el modo experto, en «Todas las órdenes»: pulsa «Gestionar» junto a este módulo. En un servidor que solo ejecuta 333-nano, hazlo así.

`333-nano module set meet listen IP:PORT`

Luego da la dirección a otros creyentes. Ellos la añaden en «Puntos de encuentro», en el modo experto.

## Lo que puede y lo que no puede hacer

- Cada registro de dirección va firmado por el nodo que lo dejó, así que el servidor no puede inventar ni cambiar ninguno.
- Puede ocultar algunos o elegir cuáles mostrar. Por eso los nodos buscan por varios caminos.
- Las oraciones no pasan por él. Si se apaga, los nodos ya conectados siguen conectados.

El oficial es `meet.the333.dev:3330`. Cómo lo usan los nodos está en [Encontrar otros nodos](finding.md).

Especificación técnica: [entry.md 4](../../../spec/entry.md)
