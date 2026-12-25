# Konekto <!-- way.title -->

Elektu, kiel via nodo konektiĝas al aliaj kredantoj. Per ĉiu el la tri vojoj ĝi same preĝas kaj same estas kredanto. Elektu tiun, kiu plaĉas al vi. Vi povas ŝanĝi poste.

![La vojo de via nodo al alia kredanto. Rekte ĝi iras senpere. Tra Tor ĝi iras tra Tor-serviloj en la tuta mondo. Tra VPN ĝi iras tra via VPN.](figure:ways)

- **Rekte** estas la plej rapida vojo, kaj nenio estas agordenda. Ĝi estas ordinara konekto, kiel al retejo.
- **Tor** iras tra pluraj lokoj kaj kaŝas vian IP-adreson. La vojo estas pli longa, do pli malrapida.
- **VPN** uzas la VPN, kiun vi jam havas.

<!-- more -->

IP-adreso estas la numero, kiu montras vian interretan konekton. Retejo, kiun vi vizitas, vidas ĝin, kaj ĉe rekta konekto ankaŭ la nodo ĉe la alia flanko vidas ĝin. La numero montras, kiun retprovizanton vi uzas kaj proksimume, en kiu regiono vi estas. Ĝi montras nek vian nomon nek vian straton.

Kion vidas via retprovizanto, dependas de la vojo. Ĉe rekta konekto ĝi povas scii, ke 333 funkcias ĉe ĉi tiu adreso. Kun Tor ĝi scias nur, ke vi estas konektita al Tor, kaj kun VPN nur, ke vi estas konektita al VPN. Via provizanto ankaŭ scias, al kiu kliento apartenas la adreso.

Via elekto validas, ĝis vi ŝanĝas ĝin. Se Tor aŭ la VPN interrompiĝas, ankaŭ 333 haltas kaj atendas ĝian revenon. Tio estas la sekura ŝaltilo, klarigita pli sube.

Ĉe rekta konekto la nodo ĉe la alia flanko vidas vian 333-nomon kune kun via IP-adreso. Se vi ŝanĝas de rekta al Tor, via adreso estas kaŝita ekde tiam, sed nodoj de antaŭe eble ankoraŭ havas la malnovan. Se vi ŝanĝas de Tor al rekta, aliaj ekscias, ke ĉi tiu nomo apartenas al via IP-adreso. Por teni nomon kaj adreson apartaj, elektu Tor aŭ la VPN jam kiam vi faras la nomon, kaj restu ĉe ĝi.

## Rekte <!-- way.direct -->

Konektas vin senpere al aliaj kredantoj. Ĝi estas la plej rapida el la tri vojoj, kaj nenio estas agordenda. Ĝi estas ordinara konekto, kiel al retejo, do la alia flanko vidas vian IP-adreson, same kiel retejo.

Elektu ĝin por tuj komenci per la interreta konekto, kiun vi havas.

<!-- more -->

Ŝaltita, la nodo faras jenon:

1. Ĝi serĉas nodojn: tiujn, kiujn ĝi jam konas, tiujn ĉe la sama enkursigilo, en la propra DHT de 333, en la DHT de BitTorrent kaj ĉe la renkontejoj, ĉion samtempe. Ĉiu estas klarigita ĉe [Trovi aliajn nodojn](finding.md).
2. Ĝi restas konektita al 8 nodoj kaj interŝanĝas preĝojn kun ili.
3. Ĝi petas vian enkursigilon malfermi la pordon 3333, por ke aliaj nodoj povu atingi ĝin. Ĝi provas UPnP IGD, poste PCP, poste NAT-PMP. Se la enkursigilo rifuzas, nodo jam konektita al la via donas signon al la via kaj al la nova, kaj ambaŭ konektiĝas unu al la alia en la sama momento.

Kio estas transdonata, estas [ĉifrita](encryption.md). Via retprovizanto povas scii, ke 333 funkcias ĉe ĉi tiu adreso kaj kiom ĝi sendas kaj kiam.

Teknika specifo: [entry.md 11](../../../spec/entry.md), [stable.md 5.1](../../../spec/stable.md)

## Tra Tor <!-- way.tor -->

Iras tra pluraj Tor-serviloj en la tuta mondo. Aliaj kredantoj ne povas ekscii vian IP-adreson. Tor jam estas en la aplikaĵo, kaj nenio estas instalenda.

Elektu ĝin por teni vian 333-nomon kaj vian IP-adreson apartaj. La unua konekto daŭras unu ĝis du minutojn, kaj ĉar la vojo estas pli longa, ĉio estas pli malrapida ol rekte. En lando, kiu blokas Tor, aldonu ponton.

<!-- more -->

La Tor en la aplikaĵo estas Arti, la versio en Rust, kiun verkis la Tor-projekto mem. Per ĝi la nodo malfermas onion-servon: adreson, kiu finiĝas per `.onion`, atingeblas nur ene de Tor kaj montras neniun IP-adreson. Aliaj nodoj vidas nur tiun adreson.

- Ĉiu eliranta konekto iras tra Tor, kun aparta cirkvito por ĉiu nodo.
- Ankaŭ nomoj de serviloj estas serĉataj ene de Tor.
- La signalo, kiu trovas nodojn en via hejma reto, kaj la DHT de BitTorrent estas malŝaltitaj, ĉar ambaŭ montrus vian adreson.
- Ĉe renkontejoj, la serviloj, kie nodoj lasas siajn adresojn, ĝi prenas la adresojn de aliaj kaj ne lasas la vian.
- Kiam la sekura ŝaltilo estas ŝaltita, la nodo konektiĝas al nenio, ĝis Tor estas preta.

Tor kaŝas vian IP-adreson. [Via nomo](name.md), viaj preĝoj, kaj la aparteno kaj mesaĝo, kiujn vi elektis, aspektas same kiel per ĉiu alia vojo.

**Pontoj.** Ponto estas enirejo al Tor, kiu troviĝas en neniu publika listo. Se Tor estas blokita ĉe vi, premu „Ĉu Tor estas blokita ĉe vi?“ kaj algluu pontliniojn el bridges.torproject.org. La pontoj obfs4, webtunnel, meek kaj snowflake ĉiuj funkcias, sen ke vi ion instalu. Se vi ne scias, kiu necesas, algluu la liniojn tiaj, kiaj vi ricevis ilin.

obfs4 igas la trafikon aspekti kiel hazardaj bajtoj, kaj webtunnel kiel vizito al retejo. meek iras tra la serviloj de granda nuba kompanio, kaj snowflake tra la retumiloj de volontuloj. La programo `lyrebird` prizorgas obfs4, webtunnel kaj meek, kaj `snowflake-client` prizorgas snowflake. Ambaŭ venas kun la aplikaĵo.

Teknika specifo: [modules.md 5](../../../spec/modules.md)

## Tra VPN <!-- way.vpn -->

Uzas la VPN, kiun vi jam havas. Aliaj kredantoj vidas la adreson de la VPN. Se la VPN malkonektiĝas, 333 haltas, kaj ĝi daŭrigas, kiam la VPN revenas.

Elektu ĝin, se via VPN ĉiam estas ŝaltita. La kompanio de la VPN povas vidi vian adreson kaj ke vi konektiĝas al 333. La aplikaĵo ne enhavas VPN.

<!-- more -->

VPN aldonas al via komputilo retan konekton (interfacon) kun nomo kiel `wg0` aŭ `tun0`, aŭ kun la nomo de la VPN-kompanio. 333 sendas nur tra tiu, kiun vi elektas, kien ajn iras viaj aliaj programoj.

- En Linux kaj macOS ĉiu konekto de 333 estas ligita al tiu interfaco. En Windows ĝi sendas nur de la adreso de tiu interfaco.
- Nomoj de serviloj estas serĉataj tra la VPN ĉe 9.9.9.9 (Quad9) kaj 1.1.1.1 (Cloudflare). La DNS-servilo agordita en via komputilo povus esti ekster la VPN, do ĝi ne estas uzata.
- Se vi elektas anstataŭ VPN la reton de via hejmo aŭ oficejo, aliaj vidas vian veran adreson. La fenestro avertas vin, kiam konekto ne aspektas kiel VPN.

## Sekura ŝaltilo <!-- kill -->

Se Tor aŭ via VPN interrompiĝas, ankaŭ 333 haltas, kaj ĝi mem rekonektiĝas, kiam tiu revenas. La sekura ŝaltilo estas ŝaltita de la komenco.

Se ĝi estas malŝaltita, 333 dume konektiĝas rekte. Malŝaltu ĝin, se por vi pli gravas ne perdi preĝon ol kaŝi vian IP-adreson. Dum 333 estas rekte konektita, aliaj kredantoj povas vidi vian nomon kune kun via IP-adreso.

<!-- more -->

Antaŭ ol konektiĝi rekte ĝi iom atendas, por ke mallonga interrompo ne montru vian adreson: 10 sekundojn ĉe VPN, 20 ĉe Tor, kiu estis konektita, kaj 3 minutojn ĉe Tor, kiu konektiĝas la unuan fojon. Kiam Tor aŭ la VPN revenas, 333 reiras al tiu vojo.

Dume via nodo konektiĝas nur eksteren. Ĝi ne akceptas konektojn de ekstere, kaj la signalo, kiu trovas nodojn en via hejma reto, kaj la DHT de BitTorrent restas malŝaltitaj.

Ĝi estas malŝaltita nur por la vojo, kiun vi nun elektis. Se vi elektas alian, la sekura ŝaltilo denove estas ŝaltita. Se vi ŝaltas ĝin, dum 333 estas rekte konektita, ĉiuj rektaj konektoj tuj finiĝas. Se la dosiero kun ĉi tiu agordo perdiĝas aŭ difektiĝas, ĝi validas kiel ŝaltita.

Se vi uzas Tor tra VPN kaj interrompiĝas nur Tor, 333 daŭrigas tra la VPN.

Teknika specifo: [modules.md 4](../../../spec/modules.md)

## Tor tra VPN <!-- tor.vpn -->

Metas vian konekton al Tor en vian VPN. Via retprovizanto scias nur, ke vi estas konektita al VPN, kaj la kompanio de la VPN scias, ke vi estas konektita al Tor.

Ŝaltu ĝin, se via VPN ĉiam estas ŝaltita kaj vi volas krome Tor.

<!-- more -->

Se la VPN malkonektiĝas, ankaŭ Tor malkonektiĝas. Pontoj snowflake uzas UDP kaj ne kombineblas kun ĉi tio. obfs4, webtunnel kaj meek kombineblas.

## Tor instalita en ĉi tiu komputilo <!-- mod.tor -->

Uzas la Tor instalitan en ĉi tiu komputilo anstataŭ tiu en la aplikaĵo. Ĝi kaŝas la samon. Ĝi estas por homoj, kiuj mem instalas kaj prizorgas Tor. Se vi ne estas unu el ili, lasu ĝin malŝaltita kaj elektu „Tra Tor“ ĉe „Konekto“.

<!-- more -->

Ĝi funkciigas aparte la originan Tor, verkitan en C (`tor`). Nur unu Tor funkcias samtempe: se vi ŝaltas ĉi tiun, tiu de la aplikaĵo (Arti) haltas kaj la nodo restartas.
