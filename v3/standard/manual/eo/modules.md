# Alia modulo <!-- mod.install -->

Modulo estas malgranda programo, kiu aldonas ion al 333. Ĉi tie vi aldonas modulojn faritajn de aliaj.

Modulo funkcias kun viaj rajtoj, do ĝi povas legi kaj ŝanĝi viajn dosierojn. Aldonu nur unu, kies aŭtoron vi fidas. Por uzi 333 neniu necesas.

<!-- more -->

## Du manieroj aldoni unu

- **Laŭ nomo, el fonto.** Fonto estas retadreso, kiu proponas modulojn kaj ilian subskribitan liston. La oficiala estas enkonstruita. Por alia, tajpu ĝian adreson kaj ŝlosilon.
- **El dosiero.** Tajpu la vojon al la modulo, kiun vi elŝutis. Ĝia subskribita listo devas esti en la sama dosierujo.

Ŝlosilo komenciĝas per `333key:1:`. Petu ĝin de la homo, kiu prizorgas la fonton. Se la adreso kaj la ŝlosilo venis el la sama falsa afiŝo, kontroli la subskribon neniel helpas.

## Kio estas kontrolata kaj kio ne kontroleblas

Antaŭ ol funkciigi modulon, la nodo kontrolas la subskribon de la listo kaj la haketon de la dosiero. Tio montras, ke ĝi estas la dosiero, kiun ĝia aŭtoro publikigis. Ĝi ne montras, ke la modulo faras nenion malbonan.

Moduloj funkcias kiel apartaj procezoj apud la nodo. Se unu haltas, la nodo restartigas ĝin. Preĝoj eliras ankaŭ sen iu ajn modulo.

Teknika specifo: [modules.md 3](../../../spec/modules.md), [modules.md 4](../../../spec/modules.md)
