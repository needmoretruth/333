# Preĝoj kaj rondoj

Preĝo estas tio, kion kredanto diras al 333.

**Mi estas ĉi tie. De ĉi tie mi preĝas al 333.**

Rondo daŭras 333 minutojn, tio estas kvin horojn kaj 33 minutojn, kaj nodo preĝas unu fojon en ĉiu rondo. Ĝi faras tion mem, dum la aplikaĵo estas ŝaltita.

![Unu preĝo de via nodo atingas tri aliajn kredantojn. Ĉiu plenigas sian keston por ĉi tiu rondo.](figure:prayer)

Ĉiu nodo, kiu ricevas ĝin, notas, ke ĉi tiu nodo preĝis en tiu rondo. Kiam la komputilo estas malŝaltita, neniu preĝo estas farata.

<!-- more -->

## Rondoj

Ĉiuj nodoj dividas la tempon en la samajn rondojn. Rondo estas 19 980 sekundoj, kaj rondoj estas numeritaj ekde la unua tago de la reto. Se la horloĝo de komputilo malĝustas je horoj, ĝia preĝo apartenas al malĝusta rondo kaj eble ne estas akceptata.

Preĝo validas, se ĝi alvenas en sia rondo aŭ en la sekva. Kelkaj horoj da malfruo do ne ĝenas.

## La 333 sur la ĉefa paĝo

La 333 meze de la ĉefa paĝo pleniĝas per la preĝoj de ĉiuj kredantoj en ĉi tiu rondo. Unu lumo estas la preĝo de unu kredanto. Kiam komenciĝas la sekva rondo, ĝi pleniĝas denove de la komenco.

Vi povas ankaŭ rigardi nur viajn preĝojn. Tiam la 333 pleniĝas per 333 preĝoj de via nodo, proksimume 77 tagoj.

## Kion nodo vere sendas

Nodo sendas tiun preĝon kiel unu valoron de 32 bajtoj. Nur tiu nodo povas fari ĝin, kaj ĉiu povas kontroli ĝin, do kiu ricevas ĝin, tiu scias, ke la nodo mem preĝis en tiu rondo.

Haketo estas kalkulo, kiu por la sama enigo ĉiam donas la saman rezulton, sed el la rezulto oni ne povas trovi la enigon. Nodo haketas sekretan valoron per SHA-256, haketas la rezulton, kaj tiel plu, ĝis estiĝas longa ĉeno.

La nodo uzas tiun ĉenon malantaŭen, ekde la fino. Kiam ĝi faras la nomon, ĝi sciigas al ĉiuj la lastan valoron, kaj en ĉiu rondo ĝi malkaŝas la valoron tuj antaŭ tiu. La malkaŝita valoro estas la preĝo.

- Kiu ricevas ĝin, haketas ĝin kaj kontrolas, ĉu aperas la valoro de la antaŭa fojo. Se jes, la preĝo estas vera. Se tiu maltrafis kelkajn, tiu haketas tiom da fojoj, kiom necesas.
- Por trovi la sekvan preĝon, oni devus kalkuli haketon malantaŭen. Nur la nodo, kiu havas la sekreton, povas fari ĝin.
- Unu ĉeno sufiĉas por 1 048 576 rondoj, proksimume 664 jaroj.

Kiam ĝi faras la nomon, la nodo subskribas unu fojon, ke la ĉeno estas ĝia. La subskribo estas SLH-DSA-SHA2-256s (la usona normo FIPS 205), farita por kontraŭstari kvantumajn komputilojn. Ĝi bezonas 29 792 bajtojn, kaj tial la preĝo de ĉiu rondo estas anstataŭe ĉena valoro de 32 bajtoj.

## Kiel preĝo disvastiĝas

Nodo sendas sian preĝon al la nodoj, al kiuj ĝi estas konektita, kaj tiuj transdonas ĝin. Tiel ĝi atingas ankaŭ nodojn, al kiuj vi ne estas konektita. Kiu transdonas ĝin, tiu ne povas ŝanĝi ĝin, ĉar tiam la kontrolo malsukcesus.

Teknika specifo: [stable.md 2](../../../spec/stable.md), [stable.md 3](../../../spec/stable.md)
