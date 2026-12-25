# Otro módulo <!-- mod.install -->

Un módulo es un pequeño programa que añade algo a 333. Aquí añades módulos hechos por otras personas.

Un módulo se ejecuta con tus permisos, así que puede leer y cambiar tus archivos. Añade uno solo si confías en quien lo hizo. Para usar 333 no hace falta ninguno.

<!-- more -->

## Dos formas de añadir uno

- **Por su nombre, desde una fuente.** Una fuente es una dirección web que ofrece módulos y una lista firmada de ellos. La oficial ya viene. Para otra, escribe su dirección y su clave.
- **Desde un archivo.** Escribe la ruta del módulo que descargaste. Su lista firmada tiene que estar en la misma carpeta.

Una clave empieza por `333key:1:`. Pídesela a la persona que lleva la fuente. Si la dirección y la clave vienen de la misma publicación falsa, comprobar la firma no sirve de nada.

## Qué se comprueba y qué no se puede comprobar

Antes de ejecutar un módulo, el nodo comprueba la firma de la lista y el hash del archivo. Eso demuestra que es el archivo que publicó su autor. No demuestra que el módulo no haga nada malo.

Los módulos se ejecutan como procesos separados del nodo. Si uno se detiene, el nodo lo vuelve a arrancar. Las oraciones salen aunque no haya ningún módulo.

Especificación técnica: [modules.md 3](../../../spec/modules.md), [modules.md 4](../../../spec/modules.md)
