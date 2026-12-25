# Cifrado

Impide que otros lean lo que se envían los nodos. Una oración es pública, no un secreto. Lo que oculta es con qué nodos trata este ordenador y qué se dicen.

<!-- more -->

El cifrado no oculta tu dirección IP. Para eso, elige Tor o una VPN en [Conexión](connection.md).

## Cifrar las conexiones <!-- set.encrypt -->

Cifra lo que va y viene entre este nodo y los demás. Está encendido desde el principio. Si está apagado, tu proveedor de internet o alguien en la misma wifi puede leer lo que contiene.

Apenas hay motivos para apagarlo. Hay quien lo hace al probar, para ver el tráfico.

<!-- more -->

Al empezar una conexión, sus claves se acuerdan de dos maneras que se usan juntas.

- X25519, el intercambio de claves más usado hoy, dentro del protocolo Noise como `Noise_NX_25519_ChaChaPoly_SHA256`.
- ML-KEM-768, diseñado para resistir a los ordenadores cuánticos.

Aunque se rompa una de las dos, sin la otra no se puede leer el contenido. Quien vigila la línea puede ver que en esta dirección hay un nodo de 333 y cuánto envía y cuándo.

Si el otro nodo tiene el cifrado apagado, esa conexión va sin cifrar. Para rechazarlas, enciende el ajuste siguiente.

Especificación técnica: [stable.md 5.1](../../../spec/stable.md)

## Solo nodos que cifran <!-- set.only -->

No se conecta con nodos que tengan el cifrado apagado. Enciéndelo si quieres que este nodo nunca use una conexión sin cifrar.

Habrá algo menos de nodos con los que conectarse. Sus oraciones llegan a través de otros nodos, así que el número de creyentes no cambia.

<!-- more -->

Necesita que «Cifrar las conexiones» esté encendido. Si alguien en la línea finge que el otro lado no puede cifrar, tampoco se conecta.
