# ESP32-plato <!-- mod.esp32 -->

Funkciigas plian nodon sur plato granda kiel fingro. Ankaŭ tiu nodo estas kredanto kaj preĝas sub sia propra nomo. En vifio ĝi daŭre preĝas, eĉ kiam ĉi tiu komputilo estas malŝaltita.

Ŝaltu ĝin, se vi havas platon, kaj lasu ĝin malŝaltita, se ne. Plato uzas tre malmulte da elektro, do ĝi bone taŭgas por funkcii la tutan tagon.

<!-- more -->

## Kiuj platoj taŭgas

ESP32-S3 kun 16 MB da fulmmemoro kaj 8 MB da PSRAM. En vendejoj ĝi ofte nomiĝas N16R8. Necesas ankaŭ USB-kablo, kiu portas datumojn.

## Prepari platon

1. Metu la kablon en la ingon de la plato markitan USB, ne en tiun markitan UART.
2. Premu „Instali mikroprogramon“. La programo, kiu estis sur la plato, malaperas.
3. Elektu „Konekti al vifio“ aŭ „Konekti tra ĉi tiu komputilo“. Taŭgas nur vifio de 2,4 GHz.

Kiam ĝi estas en la vifio, vi povas lasi ĝin ĉe telefona ŝargilo.

## Kion la plato faras

Ĝi preĝas kaj kontrolas la preĝojn de aliaj. Ĉar ĝi havas malmulte da memoro, ĝi kontrolas ĝis 300 nodojn. La horon ĝi prenas de pool.ntp.org. Kun ekrano (OLED SH1106) ĉe GPIO 8 kaj 9 ĝi montras, kiel ĝi fartas.

Plato en vifio konektiĝas rekte. Eĉ se ĉi tiu komputilo uzas Tor, aliaj kredantoj vidas la IP-adreson de plato en vifio.
