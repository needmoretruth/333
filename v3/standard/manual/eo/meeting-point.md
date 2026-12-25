# Funkciigi renkontejon <!-- mod.meet -->

Malfermas en ĉi tiu komputilo servilon, kiu helpas novajn nodojn trovi aliajn. Nodoj preterpasas, lasas siajn adresojn kaj prenas tiujn de aliaj.

Ĝi taŭgas por iu, kiu havas ĉiam funkciantan servilon kaj volas, ke 333 malpli dependu de unu sola. Por esti kredanto ĝi ne necesas. La adreso de la servilo estas publika, kaj ĝi ekscias la adreson de ĉiu nodo, kiu preterpasas.

<!-- more -->

## Malfermi unu

Necesas konstanta IP-adreso kaj pordo atingebla de ekstere. Luita servilo taŭgas pli bone ol komputilo malantaŭ hejma enkursigilo. La adreson vi agordas en la sperta reĝimo, ĉe „Ĉiuj komandoj“: premu „Administri“ apud ĉi tiu modulo. En servilo, kie funkcias nur 333-nano, faru jene.

`333-nano module set meet listen IP:PORT`

Poste donu la adreson al aliaj kredantoj. Ili aldonas ĝin ĉe „Renkontejoj“ en la sperta reĝimo.

## Kion ĝi povas kaj kion ne

- Ĉiu adresnoto estas subskribita de la nodo, kiu lasis ĝin, do la servilo povas nek elpensi nek ŝanĝi iun.
- Ĝi povas kaŝi iujn aŭ elekti, kiujn montri. Tial nodoj serĉas unu la alian laŭ pluraj vojoj.
- Preĝoj ne iras tra ĝi. Se ĝi haltas, jam konektitaj nodoj restas konektitaj.

La oficiala estas `meet.the333.dev:3330`. Kiel nodoj uzas ĝin, legiĝas ĉe [Trovi aliajn nodojn](finding.md).

Teknika specifo: [entry.md 4](../../../spec/entry.md)
