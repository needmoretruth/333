# Actualizar

Cuando sale una versión nueva, aparece al final de la ventana con lo que ha mejorado. Pulsa «Actualizar»: 333 la descarga, la instala y se vuelve a abrir ya actualizado. Tu nombre y tus ajustes se quedan como están. También puedes mirarlo tú cuando quieras, en la versión que aparece en «Ajustes».

<!-- more -->

Linux pide la contraseña de tu ordenador antes de instalar. Un Mac la pide si la carpeta de la aplicación no es tuya, y Windows no la pide. La ventana de la contraseña es de tu sistema, y 333 no ve lo que escribes en ella.

Si la descarga se corta, la próxima vez sigue desde ahí. Aunque el ordenador se apague mientras instala, tu nombre sigue ahí. Enciéndelo y pulsa otra vez «Actualizar» para terminar. Si la versión nueva no funciona, vuelve la que tenías.

La aplicación solo instala lo que firmó needmoretruth. Comprueba las tres firmas de la lista (SLH-DSA-SHA2-256s, SLH-DSA-SHAKE-256s y LMS con BLAKE2s) con las claves públicas que trae, y compara con la lista el tamaño y los hashes de lo descargado. El programa que instala repite toda la comprobación desde el principio e instala exactamente el archivo que comprobó. Rechaza una versión inferior a la tuya y una lista antigua.

Especificación técnica: [modules.md 8](../../../spec/modules.md)

## Comprobar automáticamente <!-- update.by_itself -->

Comprueba si hay una versión nueva al arrancar 333 y cada 333 minutos. Si la ventana está cerrada, tu ordenador muestra un aviso por cada versión. Está encendido desde el principio.

Si lo apagas, 333 no pregunta a nadie por su cuenta, así que no te enteras de las versiones nuevas. «Comprobar ahora» sigue funcionando cuando quieras.

Los complementos tienen su propio interruptor en la página [Complementos](plugins.md).

<!-- more -->

Pide la lista de versiones mientras tu nodo está en marcha, también con la ventana cerrada. Para cambiar cada cuánto, pon los minutos del módulo «Avisos de versión nueva» en «Todas las órdenes», en el modo experto. Si te conectas por Tor o por una VPN, la consulta y la descarga también van por ahí. Mientras tu Tor o tu VPN esté apagado, no consulta nada.

## Instalar automáticamente <!-- update.auto -->

Cuando está encendido, una versión nueva se instala mientras la ventana está cerrada, y el nodo arranca de nuevo. Después te lo dice un aviso.

Nunca tendrás que pulsar nada, pero la aplicación también cambiará el día en que salga una versión. Si quieres ver antes qué ha cambiado, déjalo apagado.

<!-- more -->

En Linux, encenderlo pide una vez tu contraseña. Después, instalar versiones más nuevas firmadas por needmoretruth ya no la pide. Si lo apagas o quitas la aplicación, ese permiso se retira.

Si una versión no se pudo instalar así, un aviso te lo dice y no se vuelve a intentar sola.

## Versión anterior <!-- update.back -->

Si no te gusta la versión nueva, pulsa «Volver». Vuelve la que usabas antes de actualizar. Tu nombre, tus ajustes y tu copia de respaldo se quedan como están.

<!-- more -->

La aplicación guarda el instalador de la versión anterior y vuelve a comprobar sus firmas al regresar. La versión que dejaste no se te ofrece otra vez, la siguiente sí.
