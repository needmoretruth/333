# Leteroj <!-- mod.mail -->

Skribu al iu ajn kredanto, kies 333-nomon vi konas, kaj legu la respondon. Se ĝia komputilo estas malŝaltita, komputiloj de aliaj kredantoj tenas vian leteron sigelita kaj transdonas ĝin, kiam tiu komputilo ekfunkcias.

Ankaŭ la alia persono devas havi leterojn ŝaltitaj. Se ankoraŭ ne, tio, kion vi skribas, atendas kaj foriras, kiam tiu ŝaltas ilin. Via komputilo devas tiam funkcii.

Dum leteroj estas ŝaltitaj, ankaŭ via komputilo tenas sigelitajn leterojn de aliaj. Por tio ĝi pruntas ĝis 256 MB, kaj vi povas ŝanĝi tion en la agordoj de leteroj.

<!-- more -->

## Kiom malproksimen ĝi venis

| | |
|---|---|
| Sendas | Estas serĉata alia komputilo, kiu tenu ĝin. Lasu 333 ŝaltita. |
| Survoje | Alia komputilo havas ĝin. Vi povas malŝalti la vian. |
| Alvenis | La komputilo de la alia persono malfermis ĝin. Ĝi ne diras, ĉu tiu legis ĝin. |
| Atendas | Tiu ne ŝaltis leterojn, aŭ vi ankoraŭ ne scias. |

Komputilo tenas leteron 30 tagojn. Se ĝis tiam ĝi ne alvenis, via nodo sendas ĝin denove, kiam ajn ĝi funkcias, kaj ĉesas post 180 tagoj. Se la alia persono malŝaltis „Sciigi pri la alveno“, letero restas survoje, eĉ kiam ĝi jam alvenis.

Ankaŭ bildoj kaj dosieroj iras kiel letero, ĝis proksimume 15 MB ĉiu.

## Homoj, kiujn vi ne konas

Leteroj de nomo, al kiu vi neniam skribis kaj kiun vi ne akceptis, venas aparte. Akceptu ĝin aŭ respondu, kaj la sekvaj iras en vian liston. Se vi blokas nomon, ĝiaj leteroj kaj afiŝoj malaperas de ĉi tie, kaj ĝi ne ekscias tion.

La marko apud nomo diras, ĉu ĝi estas kredanto, laŭ la preĝoj, kiujn via propra nodo vidis. Ankaŭ nomo, kiu ne estas kredanto, povas skribi. Se vi volas vidi nur kredantojn, ŝanĝu tion en la agordoj de leteroj.

## Skribi al ĉiuj

Afiŝon povas legi ĉiu, kiu havas leterojn ŝaltitaj, kaj apud ĝi aperas la 333-nomo, kiu skribis ĝin. Komputiloj kopias afiŝojn unu de la alia, do post sendo ĝi ne repreneblas. Post 30 tagoj ĝi ne plu estas transdonata.

## Kiu povas vidi kion

- **Kion letero diras.** Malfermi ĝin povas nur la komputilo, kiu skribis ĝin, kaj tiu, al kiu ĝi iras.
- **Komputiloj, kiuj tenas leteron.** Ili vidas ĝian grandecon, ĝian tagon kaj kiam ĝi venis al ili. Ili ne vidas, de kiu ĝi estas nek al kiu ĝi iras.
- **La unua komputilo, al kiu vi donas ĝin.** Ĝi vidas la IP-adreson de la komputilo, kiu donis ĝin. Ĝi ne povas scii, ĉu vi skribis ĝin aŭ nur transdonas ĝin. Kun Tor ĝi ne vidas ankaŭ la adreson.
- **Via retprovizanto.** Ĝi povas vidi, ke eliris io granda kiel letero, kio antaŭe ne eniris. Tor kaŝas, kien ĝi iras, sed ne, ke io eliris.
- **Ke vi uzas leterojn.** Tio estas publika. Ĉiu povas vidi, ke via nomo havas ilin ŝaltitaj.
- **Iu, kiu forprenas ĉi tiun komputilon.** Tiu povas legi la leterojn, kiujn vi ricevis kaj sendis. Kiujn vi forigis, tiuj ne plu estas ĉi tie.

**Kiam kredantoj estas malmultaj**, pli facilas diveni. Se ili estas kvar, letero venas de unu el nur tri. Kiu scias, kiam leteroj moviĝis kaj kiam ĉiu sidis ĉe sia komputilo, tiu povas diveni, kiu respondis al kiu. La skribita teksto tamen restas sigelita. Ju pli da kredantoj, des pli malfacile diveni.

## Kiel ĝi estas sigelita

Ĉiu letero estas sigelita per ML-KEM-1024 kaj X25519 kune, kaj por malfermi ĝin oni devus rompi ambaŭ. La nodo de la ricevanto ĉiutage faras novan ŝlosilon kaj detruas la malnovan post 30 tagoj. Eĉ se la komputilo poste estas ŝtelita, sigelitaj leteroj, kiujn iu pli frue kopiis, restas fermitaj.

Teknika specifo: [messages.md 4](../../../spec/messages.md), [messages.md 6](../../../spec/messages.md), [messages.md 11](../../../spec/messages.md)
