# Via sekurkopio <!-- backup.title -->

Kodo, per kiu la 333-nomo de ĉi tiu nodo revenas en alia komputilo. Ĝi komenciĝas per `333backup1`.

![Eĉ se komputilo rompiĝas, la sama nomo daŭras en nova, kiam oni tajpas tie la kodon de la sekurkopio.](figure:backup)

Ĉe 333 ne ekzistas kontoj nek restarigo de pasvorto. Se ĉi tiu komputilo rompiĝas aŭ perdiĝas, nur ĉi tiu kodo redonas al vi la saman nomon. La aplikaĵo konservas ĝin en ĉi tiu komputilo, sed tiu kopio povas perdiĝi kune kun la komputilo. Notu ĝin ankaŭ sur papero aŭ metu ĝin en pasvort-administrilon.

Kiu havas la kodon, tiu povas uzi vian nomon. Montru ĝin al neniu.

<!-- more -->

## Rericevi vian nomon

1. Instalu 333 Standard en la nova komputilo kaj malfermu ĝin.
2. Premu „Mi havas inviton, sekurkopion aŭ nodan dosieron“.
3. Tajpu la kodon ĉe „Rericevi vian nomon“. Spacoj kaj majuskloj ne gravas.

Povas daŭri kelkajn minutojn, ĝis la registroj pri via nomo troviĝas en la reto. Tiu komputilo ricevas novan ŝlosilon por la nomo. La kodo, kiun vi notis, restas la sama kaj plu validas. Se 333 ankoraŭ funkcias kun ĉi tiu nomo en la malnova komputilo, ĝi haltas tie.

## Se vi perdas ĝin

333 funkcias sen la sekurkopio. Via nodo preĝas kiel antaŭe kaj restas kredanto. Tri aferoj ne plu eblas:

- rericevi la nomon en alia komputilo
- ŝanĝi la ŝlosilon de la nomo, se iu akiras la dosierojn de la nodo (en la sperta reĝimo, ĉe „Ĉiuj komandoj“)
- fini la nomon por ĉiam (en la sama loko)

Dum ĉi tiu komputilo funkcias kaj la sekurkopio estas konservita, vi povas relegi ĝin ĉe „Via sekurkopio“.

## Kie ĝi estas tenata <!-- backup.where -->

Elektu, kie la aplikaĵo tenas vian sekurkopion. **Konservi en ĉi tiu komputilo** taŭgas por plej multaj homoj. Ĝi estas kun la dosieroj de la aplikaĵo, aparte de la dosierujo de la nodo, do kopii tiun dosierujon ne donas la sekurkopion.

Elektu **Konservi en la dosierujo de la nodo**, se vi volas povi preni ĉion en unu dosierujo. Se ankaŭ aliaj uzas ĉi tiun komputilon, notu la kodon kaj elektu **Ne en ĉi tiu komputilo**.

<!-- more -->

| Elekto | Kie estas la sekurkopio |
|---|---|
| Konservi en ĉi tiu komputilo | `333-backups` en via hejma dosierujo, unu dosiero por ĉiu nomo |
| Konservi en la dosierujo de la nodo | la dosiero `backup` en tiu dosierujo |
| Ne en ĉi tiu komputilo | tie, kie vi notis ĝin |

Nur via uzanta konto povas legi la dosieron, kaj la kodo en ĝi ne estas ĉifrita. Homo aŭ programo, kiu eniras vian konton, povas legi ĝin.

## Kiel ĝi estiĝas

Ĝi estas 32 hazardaj bajtoj de la operaciumo, skribitaj kiel 68 literoj kaj ciferoj en formo nomata bech32m. Kelkaj el ili estas kontrolsignoj. Se vi miskopias eĉ unu, la aplikaĵo diras tion al vi.

El ĉi tiu kodo estas kalkulataj du specoj de ŝlosiloj. La **ŝlosilo de la nomo** estas por ĉiu tago. La **reakira ŝlosilo** servas por ŝanĝi la ŝlosilon de la nomo aŭ fini la nomon. Nova ŝlosilo estas la sekva, kalkulita el la sama kodo, kaj tial la kodo restas la sama. La dosierujo de la nodo enhavas nur la ŝlosilon de la nomo, kaj el ĝi eblas kalkuli nek la sekurkopion nek la reakiran ŝlosilon. Se vi konservis la sekurkopion en la dosierujo de la nodo, kiu kopias la dosierujon, tiu ricevas ankaŭ ĝin.

Aliaj nodoj akceptas, ke nomo transiris aŭ finiĝis, nur se la reakira ŝlosilo tion subskribis. La subskribo estas SLH-DSA (FIPS 205), normo de NIST farita por kontraŭstari kvantumajn komputilojn.

Teknika specifo: [stable.md 4.1](../../../spec/stable.md), [stable.md 4.3](../../../spec/stable.md)
