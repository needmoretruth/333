# Labori por la reto

Nodo ne nur sendas sian propran preĝon, ĝi ankaŭ helpas aliajn nodojn. Ĉiuj tri laboroj estas ŝaltitaj de la komenco, kaj ju pli da homoj lasas ilin tiaj, des pli forta estas la reto. Se vi pagas interreton laŭ la uzata kvanto, vi povas malŝalti ilin por uzi malpli.

<!-- more -->

Eĉ se vi malŝaltas ĉiujn tri, ĉi tiu nodo restas kredanto, dum ĝiaj preĝoj alvenas. Helpi ne donas avantaĝon. Se multaj nodoj malŝaltus ilin, preĝoj disvastiĝus malrapide kaj adresoj estus malfacile troveblaj.

Teknika specifo: [stable.md 7](../../../spec/stable.md)

## Sendi miajn preĝojn <!-- set.push -->

Sendas vian preĝon al konektitaj nodoj tuj, kiam rondo komenciĝas. Tio estas ŝaltita de la komenco. Se ĝi estas malŝaltita, la preĝo atendas, ĝis aliaj nodoj venas preni ĝin.

Lasu ĝin ŝaltita. Alie la preĝo disvastiĝas pli malfrue kaj eble ne alvenas ĝustatempe.

<!-- more -->

Preĝo devas alveni en sia rondo aŭ en la sekva. Eĉ kiam ĉi tio estas malŝaltita, konektitaj nodoj de tempo al tempo demandas pri novaj preĝoj kaj kunprenas ilin.

## Transdoni preĝojn de aliaj <!-- set.relay -->

Transdonas al aliaj nodoj la preĝojn, kiujn ĉi tiu nodo ricevis. Tio estas ŝaltita de la komenco. Tiel preĝoj atingas ankaŭ kredantojn, kiuj ne estas rekte konektitaj.

Se ĝi estas malŝaltita, la nodo donas nur sian propran preĝon kaj uzas malpli da trafiko.

<!-- more -->

Nodo, kiu transdonas preĝon, ne povas ŝanĝi ĝin. Ĝi kontrolas ĉiun antaŭ ol transdoni kaj forĵetas falsajn.

## Respondi DHT-demandojn <!-- set.lookups -->

Kiam alia nodo serĉas la adreson de nomo, ĉi tiu nodo diras al ĝi, kion ĝi scias. Tio estas ŝaltita de la komenco. Ĝi helpas novajn nodojn trovi sian vojon.

Se ĝi estas malŝaltita, ĝi respondas nur pri sia propra nomo.

<!-- more -->

La DHT estas adresaro, kiun la nodoj de 333 tenas kune. La nodoj plej proksimaj al nomo tenas ĝian adreson. Ili donas la adreson, kiun la nodo de tiu nomo mem publikigis kaj subskribis. Vidu [Trovi aliajn nodojn](finding.md).

Teknika specifo: [entry.md 3](../../../spec/entry.md)
