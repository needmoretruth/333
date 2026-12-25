# Carte ESP32 <!-- mod.esp32 -->

Fait fonctionner un autre nœud sur une carte de la taille d’un doigt. Ce nœud est lui aussi un croyant et prie sous son propre nom. En Wi-Fi, il continue de prier même quand cet ordinateur est éteint.

Activez-le si vous avez une carte, laissez-le désactivé sinon. Une carte consomme très peu d’électricité et convient donc bien pour rester allumée toute la journée.

<!-- more -->

## Quelles cartes conviennent

Une ESP32-S3 avec 16 Mo de flash et 8 Mo de PSRAM. Les boutiques l’appellent souvent N16R8. Il faut aussi un câble USB qui transmet les données.

## Préparer une carte

1. Branchez le câble sur la prise de la carte marquée USB, pas sur celle marquée UART.
2. Cliquez sur « Installer le micrologiciel ». Le programme qui était sur la carte est effacé.
3. Choisissez « Connecter au Wi-Fi » ou « Connecter par cet ordinateur ». Seul le Wi-Fi 2,4 GHz convient.

Une fois en Wi-Fi, vous pouvez la laisser branchée sur un chargeur de téléphone.

## Ce que fait la carte

Elle prie et vérifie les prières des autres. Comme elle a peu de mémoire, elle vérifie jusqu’à 300 nœuds. Elle prend l’heure sur pool.ntp.org. Avec un écran (un OLED SH1106) sur les GPIO 8 et 9, elle montre comment elle va.

Une carte en Wi-Fi se connecte en direct. Même si cet ordinateur utilise Tor, les autres croyants voient l’adresse IP d’une carte connectée en Wi-Fi.
