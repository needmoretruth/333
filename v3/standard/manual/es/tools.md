# Todas las órdenes

Ejecuta las órdenes de 333-nano y sus módulos dentro de la aplicación, sin terminal. En el modo experto, «Todas las órdenes» aparece en los ajustes. Para ser creyente no hace falta nada de esto.

## Dar una clave nueva a tu nombre

Hazlo si alguien puede haber copiado la carpeta de 333 de este ordenador. Todos los nodos de tu nombre pasan a una clave nueva, y la carpeta copiada ya no puede orar por ti. Las oraciones que ya hiciste vienen contigo.

Si tu copia de respaldo está en este ordenador, funciona al momento. Si no, escribes la que anotaste.

<!-- more -->

Si hay nodos del mismo nombre en otros ordenadores, configúralos de nuevo después. Tras el cambio, deja el nodo encendido para que los demás se enteren. Con una ronda basta.

Especificación técnica: [stable.md 4.3](../../../spec/stable.md)

## Terminar tu nombre

Le dice a la red que este nombre deja de orar. Terminan el nombre y todos sus nodos, y ninguna copia de respaldo los devuelve.

No uses esto para descansar un tiempo. Apaga el nodo y podrás volver a encenderlo.

## Módulos

Cada módulo se puede actualizar, reinstalar, devolver a su versión anterior o quitar. Pulsa su fila para abrir sus ajustes. Un ajuste cambiado se aplica al pulsar «Guardar» a su lado.

<!-- more -->

Al quitar un módulo se quedan los datos que reunió. El Tor que está en uso no se puede quitar aquí. Elige antes otra opción en [Conexión](connection.md).

## De dónde vienen los módulos

Los módulos vienen de la fuente oficial de 333. Si añades otra fuente, también se instalan los firmados con su clave. Quien tiene esa clave puede cambiar programas que se ejecutan en este ordenador, así que añade solo una en la que confíes.

Si apagas la fuente oficial, las actualizaciones de 333 también vienen solo de las fuentes que añadiste.

## Placa

Lee el estado de una placa ESP32, mira lo que escribe e instala en ella un firmware compilado por ti. Una placa se prepara por primera vez en la lista de módulos. Véase [Placa ESP32](esp32.md).

## Si se rompe un hash o una firma

333 comprueba las oraciones con hashes y firmas. Si alguno se rompe, toda la red tiene que pasar al método siguiente. Quien tenga la prueba pone aquí sus dos archivos, y el nodo la comprueba y la extiende. Si la prueba no es verdadera, no pasa nada.

<!-- more -->

No hace falta el permiso de nadie. Cada nodo comprueba la prueba por sí mismo, y todos cambian en la misma ronda.
