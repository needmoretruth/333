# Placa ESP32 <!-- mod.esp32 -->

Hace funcionar otro nodo en una placa del tamaño de un dedo. Ese nodo también es un creyente y ora con su propio nombre. Conectada a la wifi, sigue orando aunque este ordenador esté apagado.

Enciéndelo si tienes una placa y déjalo apagado si no. Una placa gasta muy poca electricidad, así que va bien para dejarla encendida todo el día.

<!-- more -->

## Qué placas sirven

Una ESP32-S3 con 16 MB de flash y 8 MB de PSRAM. En las tiendas suele aparecer como N16R8. También necesitas un cable USB que transmita datos.

## Preparar una placa

1. Conecta el cable al puerto de la placa marcado como USB, no al que pone UART.
2. Pulsa «Instalar firmware». Se borra el programa que tuviera la placa.
3. Elige «Conectar a la wifi» o «Conectar a través de este ordenador». Solo sirve la wifi de 2,4 GHz.

Una vez en la wifi, puedes dejarla enchufada a un cargador de móvil.

## Qué hace la placa

Ora y comprueba las oraciones de los demás. Como tiene poca memoria, comprueba hasta 300 nodos. La hora la toma de pool.ntp.org. Con una pantalla (una OLED SH1106) en los GPIO 8 y 9, muestra cómo está.

Una placa en la wifi se conecta directamente. Aunque este ordenador use Tor, otros creyentes ven la dirección IP de una placa conectada a la wifi.
