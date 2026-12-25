# Firmar o comprobar un archivo <!-- files.title -->

Firma un archivo con tu nombre de 333 y comprueba una firma que te enviaron. Ábrelo en «Mi nombre», o suelta un archivo en cualquier parte de la ventana.

Al firmar aparece junto al tuyo un segundo archivo que acaba en `.333sig`. Envía los dos. Quien los reciba los añade a 333 y ve qué nombre firmó y si el archivo sigue siendo el mismo. Si cambió una sola letra, lo dice. Funciona sin internet.

<!-- more -->

## Qué te dice una firma

Demuestra que quien tiene las claves de ese nombre firmó exactamente este archivo. No te dice quién es esa persona, ni si es verdad lo que pone el archivo. Cualquiera puede crear un nombre, así que compáralo con el que esa persona te dio por otra vía.

La fecha viene del reloj del ordenador que firmó, y ese reloj puede estar mal.

Si el nombre es creyente ahora, si ha cambiado de clave o si terminó solo se ve en un ordenador conectado a 333, porque esas noticias llegan por la red.

## Un ordenador sin internet <!-- apart.title -->

Puedes guardar las claves de tu nombre en un ordenador que nunca se conecta a internet y dejar que el que sí está conectado envíe las oraciones. Quien entre en el conectado no puede cambiar ni terminar el nombre, ni firmar archivos con él.

Entre los dos solo pasan archivos, por ejemplo en una memoria USB. No hace falta que sepas cuál es cada uno: añádelo y 333 te dice qué es y qué hacer después.

<!-- more -->

## Empezar con un nombre nuevo

1. Instala 333 Standard en un ordenador que nunca haya estado en internet y pulsa «Usar sin internet».
2. Crea un nombre y escribe su copia de respaldo en papel.
3. Elige para cuánto tiempo y haz un archivo de oraciones. Mira antes si la fecha de hoy que aparece en la pantalla es correcta.
4. Añade ese archivo a 333 en el ordenador con internet. En cada ronda envía una oración de ese nombre.

## Llevarte las claves de un nombre que ya usas

Si solo llevas la copia de respaldo, las claves se quedan también en el primer ordenador. Por eso el ordenador sin internet da al nombre una clave nueva.

1. En el ordenador conectado, abre «Un ordenador sin internet» y crea una solicitud.
2. Añádela en el ordenador sin internet y escribe la copia de respaldo.
3. Añade en el ordenador conectado la respuesta que cree. Este avisa a los demás creyentes de la clave nueva, y las oraciones siguen.
4. Borra la copia de respaldo del ordenador conectado.

Si alguien copió la copia de respaldo mientras estaba en el ordenador conectado, esto no se lo impide. Si te preocupa, crea un nombre nuevo en el ordenador sin internet.

## Si se pierde un archivo de oraciones

No contiene claves. Quien lo encuentre puede enviar las mismas oraciones hasta que se acaben, pero no puede cambiar ni terminar el nombre, ni firmar un archivo con él. En cuanto cambias la clave, todos los archivos de oraciones hechos antes dejan de servir.

## Antes de que se acaben las oraciones

«Mis nodos» muestra hasta cuándo llegan. Desde 30 días antes del final lo dice también la primera pantalla, y recibes un aviso 30 días antes, 7 días antes y cuando se han acabado. Haz un archivo nuevo en el ordenador sin internet y añádelo.

El nombre es creyente desde su primera oración. Si el siguiente archivo llega un poco tarde, lo sigue siendo, igual que con un nodo apagado unos días.

## Cambiar o terminar el nombre

En el ordenador conectado, elige qué quieres hacer y crea una solicitud. El ordenador sin internet muestra lo que va a firmar y crea una respuesta cuando lo aceptas. La respuesta lleva oraciones nuevas, así que siguen sin interrupción.

El ordenador sin internet no se cree sin más una solicitud. Si no encaja con lo que se firmó allí, no firma nada y dice por qué.

La afiliación y el mensaje se ponen directamente en el ordenador conectado. No necesitan la firma del otro.

## En un terminal

`333-nano offline` hace lo mismo: `sign FILE` firma, `check SIGNATURE` comprueba y `open FILE` recibe un archivo del otro ordenador. Sin internet, `333-nano --offline enter` crea un nombre y `333-nano offline prayers 366` hace las oraciones de 366 días.

## Archivos de otro ordenador <!-- mod.offline -->

El módulo que envía las oraciones preparadas, una en cada ronda. Se enciende solo cuando añades un archivo así. Si lo apagas, conserva los archivos, y las oraciones de ese nombre se detienen.

Especificación técnica: [offline.md 1](../../../spec/offline.md)
