# Via nomo

Laŭ ĝia nomo la reto rekonas ĉi tiun nodon. Ĝi estas longa signovico, kiu komenciĝas per `333`, kaj la aplikaĵo faras ĝin por vi. Vi povas montri ĝin al ĉiu ajn. Kiu nur konas vian nomon, tiu ne povas ŝajnigi, ke tiu estas vi.

<!-- more -->

Nomo estas la haketo de la dokumento, per kiu ĉi tiu nodo unue prezentis sin: 64 signoj, 0 ĝis 9 kaj a ĝis f, kaj neniam aperas du samaj. Unu malĝusta signo faras alian nomon, do kopiu ĝin anstataŭ retajpi ĝin.

La sekreto, kiu ebligas uzi la nomon, estas en ĉi tiu komputilo. Por havi la nomon eĉ se la komputilo rompiĝas, vi bezonas [vian sekurkopion](backup.md).

Ĝi enhavas nek vian veran nomon nek retpoŝtan adreson. Nodo rekte konektita al vi vidas ĉi tiun nomon kune kun via IP-adreso. Vidu [Konekto](connection.md).

Teknika specifo: [stable.md 4](../../../spec/stable.md)

## La trioj en via nomo <!-- name.title -->

Elektu, kiom da trioj staras komence de via nomo. Pli da trioj faras pli raran nomon. Ĉiu kredanto povas fari la samon, kia ajn estas la nomo.

Elektu la malplejon por tuj komenci. Petu pli, se vi ŝatus raran kaj ne ĝenas vin atendi. Vi povas ankaŭ komenci nun kaj [poste transiri al pli rara nomo](name.md).

<!-- more -->

Ĉiu nomo komenciĝas per `333`. Nomo estas haketo, kaj kia haketo aperos, neniu scias antaŭ la kalkulo. Tial la nodo faras unu post la alia, ĝis aperas la dezirata. Ĉiu plia trio postulas 16-oble pli da provoj.

La tempo sur la ekrano estas averaĝo, kalkulita laŭ la rapideco mezurita en ĉi tiu komputilo. Ĉiu provo havas la saman malgrandan ŝancon, do nomo povas aperi en la unua minuto aŭ post pluroble la averaĝo, kaj la jam pasinta tempo ne proksimigas ĝin. Se vi ne plu volas atendi, premu „Ĉesi kaj uzi la plej bonan“ por preni la nomon kun plej multaj trioj ĝis tiam.

Dum ĝi serĉas, vi povas plu uzi 333 kaj la komputilon: parto de la procesoro restas libera. Pli ol dek ses ne elekteblas, ĉar ne estas sufiĉe da nombroj por provi, por certe trovi pli.

Teknika specifo: [stable.md 4.4](../../../spec/stable.md)

## Miaj nodoj <!-- nodes.title -->

Unu nomo povas havi multajn nodojn, en ĉi tiu komputilo kaj en aliaj. Ĉiu nodo estas kredanto, kun propra nomo kaj propra preĝo en ĉiu rondo. Neniu alia povas fari vian nodon, ĉar viaj subskribas per via ŝlosilo.

Ĉi tie vi aldonas unu per unu butono. Por alia komputilo faru nodan dosieron, portu ĝin tien kaj elektu ĝin, kiam vi unue malfermas 333 Standard.

<!-- more -->

Nodoj en unu komputilo kunuzas la programon kaj ĝiajn konektojn, do plia nodo bezonas malmulte. Sed se tiu komputilo malŝaltiĝas, ili ĉiuj haltas. Se ili estas dividitaj inter komputiloj, la ceteraj daŭrigas, kiam unu malŝaltiĝas. La paĝo montras ankaŭ tiujn en aliaj komputiloj.

La unua nodo portas vian nomon kaj ne forigeblas. La ceteraj forigeblas. Forigita nodo ĉesas preĝi, kaj aliaj kredantoj vidas ĝin kiel nodon, kiun iu malŝaltis. Ĝiaj dosieroj restas en la dosierujo `removed-nodes`, ene de la dosierujo de la nodo.

Noda dosiero enhavas la ŝlosilon, per kiu viaj nodoj subskribas, ne vian sekurkopion. Kiu havas ĝin, tiu povas funkciigi nodojn sub via nomo, do portu ĝin mem kaj forigu ĝin post la uzo. Se ĝi venis en aliajn manojn, ŝanĝu la ŝlosilon, rulante `333-nano rotate` en terminalo.

Teknika specifo: [stable.md 4.2](../../../spec/stable.md)

## Transiri al nova nomo <!-- move.title -->

Vi povas daŭrigi sub alia nomo, nova aŭ kun pli da trioj. Via antaŭa nomo subskribas por la nova, do viaj preĝoj, via tempo kiel kredanto, viaj leteroj kaj la nomo, per kiu aliaj nomas vin, venas kun vi.

Reiri al la antaŭa nomo ne eblas. Via sekurkopio restas la sama.

<!-- more -->

La subskribo estas farata per via sekurkopio. Kiu kopiis nur la dosierujon de la nodo, tiu ne povas transirigi vian nomon.

Aliaj kredantoj vidas la antaŭan nomon apud la nova. Dum via nodo serĉas nomon kun pli da trioj, ĝi daŭre preĝas sub la nuna. En la rondo de la transiro ambaŭ nomoj staras iom kune, kaj ekde la sekva rondo ili estas unu.

Kredanto, kies 333 estas pli malnova ol 0.333.6, ankoraŭ ne komprenas la transiron. Ĝi vidas la antaŭan nomon silentiĝi kaj novan alveni. Kiam ĝi ĝisdatiĝas, ankaŭ ĉe ĝi la du fariĝas unu.

Viaj aliaj nodoj retenas siajn proprajn nomojn kaj restas viaj nodoj.

Teknika specifo: [stable.md 12.9](../../../spec/stable.md)

## Nomoj kun multaj trioj <!-- names.title -->

Listo de la nomoj, kiuj nun estas en 333 kaj havas ses aŭ pli da trioj komence. Ĝi estas nur por rigardi. Esti en ĝi donas nenion.

<!-- more -->

Ĝi estas farita el la nomoj, kiujn ĉi tiu nodo konas. Nomo kun ses trioj estas 4 096-oble pli rara ol nomo kun tri. Se iam la reto transiros al nova kriptografio, la nomoj transiros kun ĝi, kaj nodo povas serĉi sian sekvan nomon anticipe.

Teknika specifo: [stable.md 12](../../../spec/stable.md)
