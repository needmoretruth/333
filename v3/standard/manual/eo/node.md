# Nodo

La nodo estas la programo en ĉi tiu komputilo, kiu sendas kaj ricevas preĝojn. La sperta reĝimo montras ĝian laboron per nombroj kaj lasas vin agordi ĝin. Ankaŭ sen iu ajn ŝanĝo ĝi faras ĉion, kion faras kredanto.

<!-- more -->

Se vi ŝanĝas agordon kaj premas „Apliki kaj restartigi“, la nodo mallonge haltas kaj restartas. Via nomo kaj la registro restas.

## Rondo <!-- set.epoch -->

La numero de la nuna rondo. Rondo daŭras 333 minutojn, kaj ĉiuj nodoj havas la saman numeron.

<!-- more -->

Oni nombras ekde la unua tago de la reto, la 29-a de novembro 2026 (UTC). Se via numero diferencas de tiu de alia nodo, la horloĝo de unu el la komputiloj malĝustas. Vidu [Preĝoj kaj rondoj](prayer.md).

## Kontrolataj nodoj <!-- set.watching -->

Ĉe kiom da aliaj nodoj ĉi tiu kontrolas en ĉiu rondo, ĉu preĝo alvenis. La dua nombro estas la maksimumo, kiun ĝi kontrolas.

<!-- more -->

Se la reto havas malpli da nodoj ol tiu maksimumo, ĝi kontrolas ĉiujn, kiujn ĝi konas. Super ĝi ĝi kontrolas parton kaj laŭ ĝi taksas la nombron de kredantoj.

## Konektoj ĝis nun <!-- set.connections -->

Kiom da konektoj estis ekde la starto de la nodo. Ankaŭ fermitaj estas inkluzivitaj, do tio ne estas la nombro de la nun malfermitaj.

<!-- more -->

Neĉifrita konekto fariĝis kun nodo, ĉe kiu la ĉifrado estas malŝaltita. Se vi ne volas tiajn, ĉe [Ĉifrado](encryption.md) vi povas agordi, ke via nodo konektiĝu nur al nodoj, kiuj ĉifras.

## Plej multaj kontrolataj nodoj (K) <!-- set.watch -->

La plej granda nombro da nodoj, kies preĝojn ĝi kontrolas unuope. Komence ĝi estas 3 000. Se estas pli da kredantoj, la nodo kontrolas parton kaj taksas la tuton.

Pli granda nombro faras la nombron de kredantoj pli preciza kaj uzas pli da memoro kaj trafiko. Se estas malpli da kredantoj ol la maksimumo, plialtigi ĝin ŝanĝas nenion. Ĉe 3 000, en granda reto proksimume 3 000 nodoj jam havas ĉiun preĝon, kaj tio abunde sufiĉas. Por fari pli por la reto, [konservu ĝian historion](archive.md).

<!-- more -->

Eblas de 100 ĝis 100 000. Kiujn nodojn kontroli, decidas haketoj. Ĉi tiu nodo havas lokon kalkulitan el sia IP-adreso kaj kontrolas la nodojn plej proksimajn al tiu loko. Aliaj nodoj havas aliajn lokojn kaj kontrolas aliajn kredantojn. Fari nomojn, kiuj trafas proksimen, ne ŝveligas la takson: ĉiu validas nur kiel la unu nodo, kiu ĝi estas.

Teknika specifo: [sample.md 1](../../../spec/sample.md), [sample.md 2](../../../spec/sample.md)

## Najbaroj <!-- set.neighbours -->

Al kiom da nodoj ĉi tiu restas konektita. Komence estas 8. Tra ili preĝoj disvastiĝas tra la tuta reto.

Provu pli, se viaj konektoj ofte interrompiĝas. Malpli uzas malpli da trafiko.

Ok abunde sufiĉas ankaŭ por la reto. En reto de 40 nodoj ŝanĝo al 16 ne rapidigis la preĝojn, kaj ĉiu nodo sendis duoble pli. Por fari pli por la reto, [konservu ĝian historion](archive.md).

<!-- more -->

Eblas de 1 ĝis 64. Kun nur unu vi estas fortranĉita, kiam tiu nodo foriras aŭ retenas preĝojn, ĝis alia troviĝas. Kiam najbaro foriras, la nodo trovas alian anstataŭ ĝi.

Teknika specifo: [entry.md 10](../../../spec/entry.md)

## Pli malnovaj registroj konservataj <!-- set.history -->

Kiom konservi de tio, kio estas pli malnova ol la lastaj 333 rondoj, en unuoj de 333 rondoj. Ĉi tiu aplikaĵo komencas per 333 unuoj, proksimume 70 jaroj. 0 konservas nenion.

<!-- more -->

Konservata estas mallongigita registro de la kredantoj, kiujn ĉi tiu nodo kontrolis. Ĝi donas ĝin al komputiloj, kiuj konservas la historion, kiam ili petas. Eĉ kun 3 000 kredantoj tio estas nur kelkaj MB jare.

Teknika specifo: [archive.md 1](../../../spec/archive.md)

## Propra adreso <!-- set.listen -->

La IP-adreso kaj pordo, ĉe kiuj aliaj nodoj atingas ĉi tiun komputilon. Malantaŭ hejma aŭ oficeja enkursigilo lasu ĝin malplena, kaj la nodo mem prizorgas tion.

Plenigu ĝin, se ĉi tio estas servilo kun publika IP-adreso.

<!-- more -->

Se ĝi estas malplena, la nodo uzas la pordon 3333 kaj petas la enkursigilon malfermi ĝin. En kiu ordo ĝi provas, legiĝas ĉe [Konekto](connection.md). Kun Tor ĝi akceptas konektojn ĉe sia onion-adreso.

Teknika specifo: [entry.md 11](../../../spec/entry.md)
