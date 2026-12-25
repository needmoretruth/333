# Trovi aliajn nodojn

Ne ekzistas centra servilo kun listo de tiuj, kiuj estas en 333, do nodo mem trovas la aliajn. Ĝi uzas plurajn vojojn samtempe, kaj se unu estas blokita, la ceteraj plu funkcias. Plej multaj komputiloj konektiĝas mem, sen ajna ŝanĝo.

<!-- more -->

| Vojo | Kiu ekscias vian IP-adreson |
|---|---|
| Nodoj, al kiuj vi jam konektiĝis | tiuj nodoj |
| La loka reto | aparatoj ĉe la sama enkursigilo |
| DHT de 333 | la nodoj de 333, kiujn ĝi demandas |
| DHT de BitTorrent | la nodoj de BitTorrent, kiujn ĝi demandas |
| Renkontejoj | tiu servilo |

DHT estas adresaro dividita inter multaj komputiloj. Por trovi nomon, la nodo demandas komputilojn ĉiam pli proksimajn al ĝi, ĝis iu havas la adreson. Kun Tor la vojoj, kiuj montrus vian adreson, estas malŝaltitaj.

El kie ajn venis adreso, la nodo mem kontrolas, ĉu la alia flanko estas en la sama reto de 333. Kiu donis la adreson, tiu ne povas konduki ĝin al alia reto.

Teknika specifo: [entry.md 1](../../../spec/entry.md)

## Serĉi en ĉi tiu loka reto <!-- set.nearby -->

Trovas nodojn ĉe la sama enkursigilo. Tio estas ŝaltita de la komenco. Se 333 funkcias en pluraj komputiloj hejme, ili restas konektitaj inter si, eĉ kiam interreto mankas.

Aparatoj en ĉi tiu reto povas vidi, ke 333 funkcias en ĉi tiu komputilo. Malŝaltu ĝin, se vi preferas ne montri tion en oficejo aŭ kafejo.

<!-- more -->

Ĝi sendas mallongan signalon tra la UDP-pordo 3333 al ĉio en la loka reto. Ĝi ne iras preter la enkursigilon. Kun Tor ĝi estas malŝaltita.

Teknika specifo: [entry.md 5](../../../spec/entry.md)

## Unuaj nodoj de la DHT de 333 <!-- set.seeds -->

Nodoj demandataj unue, kiam ĉi tiu eniras la adresaron (la DHT), kiun la nodoj de 333 tenas kune. Kutime malplena. Plenigu ĝin, se vi volas eniri tra nodo, kiun vi konas.

<!-- more -->

Kiam ĝi estas ene, ĝi memoras la renkontitajn nodojn kaj ne plu bezonas ĉi tiujn. La DHT funkcias kiel Kademlia, kun 16 nodoj en ĉiu sitelo. Serĉo iras laŭ kvar apartaj vojoj, kaj se unu donas falsajn respondojn, la aliaj tamen trovas ĝin.

Teknika specifo: [entry.md 3](../../../spec/entry.md)

## DHT de BitTorrent <!-- set.mainline -->

Uzas la publikan adresaron de BitTorrent, la reto por interŝanĝi dosierojn, por trovi malproksimajn nodojn de 333. Tio estas ŝaltita de la komenco. Tiel nodoj povas trovi unu la alian, eĉ se ĉiuj serviloj de 333 haltas.

Aliaj komputiloj en tiu adresaro ekscias, ke 333 funkcias ĉe ĉi tiu IP-adreso. Se vi ne volas tion, malŝaltu ĝin. Neniuj dosieroj estas interŝanĝataj.

<!-- more -->

Ĉi tiu DHT nomiĝas Mainline kaj estas priskribita en BEP 5. Proksimume ĉiujn 25 minutojn la nodo anoncas sian adreson sub valoro, kiun 333 fiksis, kaj ricevas la aliajn adresojn tie. En oficejo aŭ lernejo, kiu blokas torentojn, ĉi tiu trafiko povas esti blokita aŭ rimarkita. Kun Tor ĝi estas malŝaltita.

Teknika specifo: [entry.md 6](../../../spec/entry.md)

## Pliaj nodoj de la DHT de BitTorrent <!-- set.mainline_nodes -->

Pliaj lokoj demandataj, kiam la nodo eniras la adresaron de BitTorrent, krom la enkonstruitaj. Necesas nur en reto, kiu blokas tiujn. Kutime malplena.

<!-- more -->

La enkonstruitaj estas `dht.transmissionbt.com:6881`, `router.bittorrent.com:6881` kaj `dht.libtorrent.org:25401`. Ilin ne prizorgas 333.

## Renkontejoj <!-- set.meet -->

Serviloj, kie nodoj lasas siajn adresojn kaj prenas tiujn de aliaj. Aldonu unu ĉi tie por uzi la servilon de alia kredanto. Se estas malplene, la enkonstruita estas uzata.

Servilo, kiun vi vizitas, ekscias la adreson de ĉi tiu nodo.

<!-- more -->

Ĝi ekscias la adreson kaj la horon de la vizito. Preĝoj ne iras tra ĝi. Ĉiu adresnoto estas subskribita de sia nodo, do la servilo ne povas elpensi iun. Kun Tor la nodo nur legas tie kaj ne lasas adreson. Por malfermi propran, vidu [Funkciigi renkontejon](meeting-point.md).

Teknika specifo: [entry.md 4](../../../spec/entry.md)

## Uzi la enkonstruitajn <!-- set.defaults -->

Uzas la renkontejon kaj la nodojn de la DHT de BitTorrent, kiuj venas kun la aplikaĵo. Tio estas ŝaltita de la komenco. Se ĝi estas malŝaltita, validas nur tiuj, kiujn vi enskribis, kaj se estas neniu, la nodo eble trovas neniun malproksiman.

Malŝaltu ĝin, se vi ne volas, ke la enkonstruita servilo eksciu vian adreson, kaj vi konas aliajn nodojn.

<!-- more -->

La enkonstruita renkontejo estas `meet.the333.dev:3330`, la oficiala. Eĉ kiam ĉi tio estas malŝaltita, la nodo konektiĝas al tiuj, kiujn ĝi jam konas, kaj al tiuj en la loka reto.

## Dosiero de adresoj <!-- set.contacts -->

Dosiero kun adresoj de nodoj, al kiuj konektiĝi unue. Se alia kredanto donis unu al vi, enskribu, kie ĝi estas. Se ne, lasu ĝin tia, kia ĝi estas.

<!-- more -->

Ĝi estas teksta dosiero kun unu adreso en ĉiu linio, `IP:PORT` aŭ `NAME@IP:PORT`. Se estas nomo, la nodo kontrolas, ĉu ĉe tiu adreso vere respondas tiu nomo.

Teknika specifo: [entry.md 7](../../../spec/entry.md)

## Nodoj, al kiuj konektiĝi unue <!-- set.direct -->

Nodoj provataj, antaŭ ol serĉi aliloke. Enskribu alian vian komputilon aŭ la nodon de amiko por resti konektita al ĝi.

<!-- more -->

Kion vi enskribas, tio iras en la dosieron de adresoj, unu en ĉiu linio, `IP:PORT` aŭ `NAME@IP:PORT`. Se IP-adreso ŝanĝiĝas, vi devas enskribi la novan.

Teknika specifo: [entry.md 7](../../../spec/entry.md)
