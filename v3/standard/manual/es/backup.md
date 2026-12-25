# Tu copia de respaldo <!-- backup.title -->

Un código que recupera el nombre de 333 de este nodo en otro ordenador. Empieza por `333backup1`.

![Aunque un ordenador se rompa, el mismo nombre sigue en uno nuevo al escribir allí el código de la copia de respaldo.](figure:backup)

En 333 no hay cuentas ni forma de restablecer una contraseña. Si este ordenador se rompe o se pierde, solo este código te devuelve el mismo nombre. La aplicación lo guarda en este ordenador, pero esa copia puede perderse con él. Anótalo también en papel o guárdalo en un gestor de contraseñas.

Quien tenga el código puede usar tu nombre. No se lo enseñes a nadie.

<!-- more -->

## Recuperar tu nombre

1. Instala 333 Standard en el ordenador nuevo y ábrelo.
2. Pulsa «Tengo una invitación, una copia de respaldo o un archivo de nodo».
3. Escribe el código en «Recuperar tu nombre». Los espacios y las mayúsculas no importan.

Pueden pasar unos minutos hasta encontrar en la red los registros de tu nombre. Ese ordenador recibe una clave nueva para el nombre. El código que anotaste no cambia y sigue sirviendo. Si 333 aún está en marcha con este nombre en el ordenador viejo, allí se detiene.

## Si la pierdes

333 funciona sin la copia de respaldo. Tu nodo ora como siempre y sigue siendo creyente. Hay tres cosas que ya no podrás hacer:

- recuperar el nombre en otro ordenador
- cambiar la clave del nombre si alguien consigue los archivos del nodo (en el modo experto, en «Todas las órdenes»)
- terminar el nombre para siempre (en el mismo sitio)

Mientras este ordenador funcione y la copia esté guardada, puedes volver a leerla en «Tu copia de respaldo».

## Dónde se guarda <!-- backup.where -->

Elige dónde guarda la aplicación tu copia de respaldo. **Guardar en este ordenador** sirve para la mayoría. Queda con los archivos de la aplicación, separada de la carpeta del nodo, así que quien copie esa carpeta no se lleva la copia de respaldo.

Elige **Guardar en la carpeta del nodo** si quieres poder llevarte todo en una sola carpeta. Si otras personas usan este ordenador, anota el código y elige **Fuera de este ordenador**.

<!-- more -->

| Opción | Dónde está la copia |
|---|---|
| Guardar en este ordenador | `333-backups` en tu carpeta personal, un archivo por nombre |
| Guardar en la carpeta del nodo | el archivo `backup` de esa carpeta |
| Fuera de este ordenador | donde la hayas anotado |

Solo tu cuenta de usuario puede leer el archivo, y el código que contiene no está cifrado. Una persona o un programa que entre en tu cuenta puede leerlo.

## Cómo se hace

Son 32 bytes al azar que da el sistema operativo, escritos como 68 letras y números en un formato llamado bech32m. Algunos son caracteres de control: si copias mal aunque sea uno, la aplicación te lo dice.

De este código se calculan dos clases de claves. La **clave del nombre** es la de cada día. La **clave de recuperación** sirve para cambiar la clave del nombre o terminar el nombre. La clave nueva es la siguiente que sale del mismo código, por eso el código no cambia. La carpeta del nodo contiene solo la clave del nombre, y de ella no se pueden calcular ni la copia de respaldo ni la clave de recuperación. Si guardaste la copia en la carpeta del nodo, quien copie la carpeta también la tiene.

Los demás nodos solo aceptan que un nombre se ha mudado o ha terminado si lo firmó la clave de recuperación. La firma es SLH-DSA (FIPS 205), un estándar del NIST pensado para resistir a los ordenadores cuánticos.

Especificación técnica: [stable.md 4.1](../../../spec/stable.md), [stable.md 4.3](../../../spec/stable.md)
