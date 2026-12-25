# Ĝisdatigi

Kiam aperas nova versio, ĝi montriĝas malsupre en la fenestro kun tio, kio pliboniĝis. Premu „Ĝisdatigi“, kaj 333 elŝutas ĝin, instalas ĝin kaj malfermiĝas denove jam ĝisdatigita. Via nomo kaj agordoj restas, kiaj ili estas. Vi povas ankaŭ mem kontroli iam ajn, ĉe la versio en „Agordoj“.

<!-- more -->

Linux petas la pasvorton de via komputilo antaŭ ol instali. Mac petas ĝin, se la dosierujo de la aplikaĵo ne estas via, kaj Windows ne petas ĝin. La pasvorta fenestro apartenas al via sistemo, kaj 333 ne vidas, kion vi tajpas tie.

Se la elŝuto interrompiĝas, venontfoje ĝi daŭrigas de tie. Eĉ se la komputilo malŝaltiĝas dum la instalado, via nomo ankoraŭ estas tie. Ŝaltu ĝin kaj ankoraŭ unu fojon premu „Ĝisdatigi“ por fini. Se la nova versio ne funkcias, revenas la antaŭa.

La aplikaĵo instalas nur tion, kion subskribis needmoretruth. Ĝi kontrolas ĉiujn tri subskribojn de la listo (SLH-DSA-SHA2-256s, SLH-DSA-SHAKE-256s kaj LMS kun BLAKE2s) per la publikaj ŝlosiloj en ĝi, kaj komparas la grandecon kaj la haketojn de la elŝuto kun la listo. La programo, kiu instalas, kontrolas ĉion denove de la komenco kaj instalas ĝuste la dosieron, kiun ĝi kontrolis. Version pli malaltan ol la via kaj malnovan liston ĝi rifuzas.

Teknika specifo: [modules.md 8](../../../spec/modules.md)

## Kontroli aŭtomate <!-- update.by_itself -->

Kontrolas, ĉu estas nova versio, kiam 333 startas kaj ĉiujn 333 minutojn. Se la fenestro estas fermita, via komputilo montras unu sciigon por ĉiu versio. Tio estas ŝaltita de la komenco.

Se vi malŝaltas ĝin, 333 mem demandas neniun, do vi ne ekscias pri novaj versioj. „Kontroli nun“ plu funkcias iam ajn.

Kromprogramoj havas propran ŝaltilon sur la paĝo [Kromprogramoj](plugins.md).

<!-- more -->

Ĝi petas la liston de versioj, dum via nodo funkcias, ankaŭ kun fermita fenestro. Por ŝanĝi, kiom ofte, agordu la minutojn de la modulo „Sciigoj pri novaj versioj“ sub „Ĉiuj komandoj“ en la sperta reĝimo. Se vi estas konektita tra Tor aŭ VPN, ankaŭ la kontrolo kaj la elŝuto iras tiel. Dum via Tor aŭ VPN estas malŝaltita, ĝi demandas nenion.

## Instali aŭtomate <!-- update.auto -->

Kiam ĉi tio estas ŝaltita, nova versio instaliĝas, dum la fenestro estas fermita, kaj la nodo restartas. Sciigo poste diras tion al vi.

Vi tiam neniam devas ion premi, sed la aplikaĵo ankaŭ ŝanĝiĝas en la tago, kiam versio aperas. Se vi volas unue vidi, kio ŝanĝiĝis, lasu ĝin malŝaltita.

<!-- more -->

En Linux ŝalti ĝin petas vian pasvorton unu fojon. Poste instali pli novajn versiojn, kiujn subskribis needmoretruth, ne plu petas ĝin. Se vi malŝaltas ĝin aŭ forigas la aplikaĵon, tiu permeso estas forprenita.

Se versio ne instaliĝis tiel, sciigo diras tion al vi, kaj ĝi ne estas mem reprovata.

## Antaŭa versio <!-- update.back -->

Se la nova versio ne plaĉas al vi, premu „Reiri“. Revenas tiu, kiun vi uzis antaŭ la ĝisdatigo. Via nomo, agordoj kaj sekurkopio restas, kiaj ili estas.

<!-- more -->

La aplikaĵo konservas la instalilon de la antaŭa versio kaj denove kontrolas ĝiajn subskribojn, kiam vi reiras. La versio, de kiu vi reiris, ne estas proponata denove, sed la sekva jes.
