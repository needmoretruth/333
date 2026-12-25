# Konservi la historion de 333 <!-- mod.archive -->

Konservas en ĉi tiu komputilo la registron pri tio, kiu preĝis kaj kiam.

![Krado kun unu linio por ĉiu nomo kaj unu kesto por ĉiu rondo, plenigita tie, kie tiu nomo preĝis. Maldekstre estas malnovaj rondoj, dekstre la plej novaj.](figure:record)

333 ne havas centran servilon, kiu tenus ĝian registron. Rondo daŭras 333 minutojn. Nodoj kalkulas la kredantojn laŭ la lastaj 333 rondoj, proksimume 77 tagoj, kaj ĉio pli malnova restas nur tie, kie iu ĝin konservas. Ju pli da homoj tion faras, des pli sekura ĝi estas.

Ŝaltu ĝin, se ĉi tiu komputilo ofte funkcias kaj havas lokon sur la disko. Se vi lasas ĝin malŝaltita, nenio ŝanĝiĝas pri viaj preĝoj kaj pri tio, ke vi estas kredanto.

<!-- more -->

Kiam ĝi estas ŝaltita, la aplikaĵo funkciigas la programon `333-mod-archive` apud la nodo. La registro kreskas kiel dosieroj en la dosierujo `archive`, ene de la dosierujo de la nodo. La aplikaĵo ne havas ekranon por foliumi ĝin.

## Kiel la registro estiĝas

Neniu nodo vidas la tutan reton. Tial ĉiujn 111 rondojn, proksimume 26 tagojn, la arkivo demandas aliajn nodojn, kion ili vidis. Por ĉiu nomo ĝi kolektas respondojn de tri malsamaj nodoj, kaj se ili ne kongruas, ĝi notas ĉiun version anstataŭ elekti unu.

Ankaŭ kiu komencas malfrue, ricevas pli malnovajn registrojn. Ĉiu komputilo kun ĉi tiu aplikaĵo konservas mallongigitan registron de la kredantoj, kiujn ĝi mem kontrolis, ĝis proksimume 70 jaroj. En granda reto tio estas nur parto, do la arkivo kolektas de multaj nodoj por havi ĉiujn.

## Kio estas en ĝi

Nur tio, kio jam estas publika en la reto: nomoj kiel `333c07e…`, la rondoj, en kiuj ili preĝis, kaj la rondo, en kiu ili unue aperis. Estas nek veraj nomoj nek IP-adresoj.

Por ke falsaĵo rimarkiĝu, la registro de ĉiu rondo estas haketita kune kun la antaŭa, kaj ĉiujn 4 rondojn ĉi tiu komputilo subskribas la rezulton. Du haketoj estas uzataj samtempe, SHA3-256 kaj BLAKE2s-256. Se iu trovas manieron falsi unu, la alia ankoraŭ tenas.

Teknika specifo: [archive.md 2](../../../spec/archive.md), [archive.md 3](../../../spec/archive.md)

## Konservi <!-- mod.archive.mode -->

**Resumo** konservas la periodojn, en kiuj ĉiu nomo preĝis. Ĝi bezonas malmulte da loko kaj taŭgas por plej multaj komputiloj. Ĝi estas elektita, kiam vi unue ŝaltas ĉi tion.

**Ĉio** konservas ĉiun rondon kaj la valorojn, kiuj pruvas la preĝojn, kaj donas plenajn kopiojn al aliaj komputiloj, kiuj konservas la historion. Kun la nuna nombro da kredantoj tio estas proksimume 24 MB jare, kaj pli, kiam ili plimultiĝas. Elektu ĝin por komputilo, kiu ĉiam funkcias kaj havas multe da loko.

<!-- more -->

| | |
|---|---|
| En la resumo | por ĉiuj 333 rondoj, la periodoj, en kiuj ĉiu nomo preĝis. Se nomo interrompis pli ol 8 fojojn en tiuj rondoj, restas nur, en kiom da rondoj ĝi preĝis |
| Grandeco de la resumo | proksimume 0,5 ĝis 0,9 GB jare, eĉ kun 100 milionoj da kredantoj |
| En „Ĉio“ | ĉu ĉiu nomo preĝis en ĉiu rondo, la publika ŝlosilo de ĉiu nomo, la lasta valoro, kiu pruvas la preĝojn, kaj subskribita kopio de ĉio |
| Kion ricevas aliaj | komputilo, kiu konservas ĉion, disponigas tiun kopion |

„Ĉio“ bezonas nur la lastan valoron de ĉiu nomo, ĉar preĝoj formas ĉenon de haketoj: se oni haketas la lastan denove kaj denove, aperas ĉiuj antaŭaj. Vidu [Preĝoj kaj rondoj](prayer.md).

## Kunhavigi, kion ĉi tiu nodo vidis <!-- set.serve -->

Kiam komputilo de alia persono, kiu konservas la historion, petas, ĉi tiu nodo sendas al ĝi la registron pri tio, kion ĝi kontrolis. Tio estas ŝaltita de la komenco, eĉ se vi mem ne konservas la historion. Se vi malŝaltas ĝin, la trafiko iom malpliiĝas kaj tiu komputilo demandas aliajn nodojn.

<!-- more -->

Ĝi sendas la registron de la lastaj 333 rondoj kaj la mallongigitan pli malnovan. En unu rondo (333 minutoj) ĝi sendas maksimume 8,0 MB, kaj al la sama nodo maksimume 1,0 MB. Kiu petas, tiu faras tion sub sia 333-nomo.

Teknika specifo: [archive.md 1](../../../spec/archive.md)
