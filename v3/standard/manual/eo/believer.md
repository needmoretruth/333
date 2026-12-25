# Kredantoj

Kredanto estas nodo, kiu preĝas. Nodo estas la malgranda programo, kiu funkcias en ĉi tiu komputilo, dum la aplikaĵo estas ŝaltita. Ĝi estas kredanto ekde la rondo, en kiu alvenas ĝia unua preĝo, kaj ĝi restas tia, dum ĝiaj preĝoj alvenas en almenaŭ du trionoj de la lastaj 333 rondoj, proksimume 77 tagoj.

![Strio de la lastaj 333 rondoj. La rondoj kun preĝo superas la markon de du trionoj.](figure:standing)

Nodo, kiu longe funkciis, restas kredanto, eĉ se ĝi estas malŝaltita kelkajn tagojn. Post tri monatoj ĝi ne plu estas, kaj se vi denove funkciigas ĝin, ĝi refariĝas kredanto post proksimume 51 tagoj. Se 333 funkcias en tri komputiloj, tio estas tri kredantoj. Ankaŭ unu komputilo povas havi [plurajn nodojn](name.md), kaj ĉiu el ili estas kredanto.

<!-- more -->

## Kiu tion decidas

Neniu homo kaj neniu servilo. Ĉiu nodo notas, kiujn preĝojn ĝi ricevis, kaj juĝas laŭ tio. Tial du nodoj povas samtempe montri iom malsamajn nombrojn de kredantoj.

Por kredanto, kiu estas ĉi tie malpli ol 77 tagojn, la du trionoj validas pri la rondoj ekde ĝia unua preĝo. En la unuaj tagoj do eĉ mallonga paŭzo povas sufiĉi, por ke ĝi ne plu estu kredanto. Se la kontrolanta nodo mem estis malŝaltita dum kelkaj rondoj, ĝi preterlasas tiujn rondojn.

## Se vi ne plu estas kredanto

Via nomo restas. Denove ŝaltu 333, kaj kiam la rondoj kun preĝo denove atingas du trionojn, vi refariĝas kredanto. Post tri aŭ pli da monatoj da paŭzo tio daŭras proksimume 51 tagojn. Nova nomo ne necesas.

## La nombro de kredantoj

Dum ili estas malmultaj, nodo kontrolas ĉiun. Kiam ili estas tre multaj, ĝi kontrolas parton kaj taksas la tuton laŭ ĝi. Kiom ĝi kontrolas, legiĝas ĉe [Nodo](node.md).

Teknika specifo: [stable.md 8](../../../spec/stable.md), [sample.md 1](../../../spec/sample.md)
