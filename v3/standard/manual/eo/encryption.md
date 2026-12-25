# Ĉifrado

Malhelpas, ke aliaj legu, kion nodoj sendas unu al la alia. Preĝo estas publika, ne sekreta. Kaŝita estas, kun kiuj nodoj ĉi tiu komputilo rilatas kaj kio iras inter ili.

<!-- more -->

Ĉifrado ne kaŝas vian IP-adreson. Por tio elektu Tor aŭ VPN ĉe [Konekto](connection.md).

## Ĉifri konektojn <!-- set.encrypt -->

Ĉifras, kio iras inter ĉi tiu nodo kaj la aliaj. Tio estas ŝaltita de la komenco. Se ĝi estas malŝaltita, via retprovizanto aŭ iu en la sama vifio povas legi la enhavon.

Apenaŭ ekzistas kialo malŝalti ĝin. Iuj faras tion dum provoj, por rigardi la trafikon.

<!-- more -->

Komence de konekto ĝiaj ŝlosiloj estas interkonsentataj en du manieroj, kiuj validas kune.

- X25519, la nuntempe vaste uzata interŝanĝo de ŝlosiloj, ene de la protokolo Noise kiel `Noise_NX_25519_ChaChaPoly_SHA256`.
- ML-KEM-768, farita por kontraŭstari kvantumajn komputilojn.

Eĉ se unu el ili estas rompita, sen la alia la enhavo ne legeblas. Kiu observas la linion, tiu povas vidi, ke nodo de 333 funkcias ĉe ĉi tiu adreso kaj kiom ĝi sendas kaj kiam.

Se ĉe la alia nodo la ĉifrado estas malŝaltita, tiu konekto estas neĉifrita. Por rifuzi tiajn, ŝaltu la sekvan agordon.

Teknika specifo: [stable.md 5.1](../../../spec/stable.md)

## Nur nodoj, kiuj ĉifras <!-- set.only -->

Ne konektiĝas al nodoj, ĉe kiuj la ĉifrado estas malŝaltita. Ŝaltu ĝin, se vi volas, ke ĉi tiu nodo neniam uzu neĉifritan konekton.

Estas iom malpli da nodoj por konektiĝi. Iliaj preĝoj venas tra aliaj nodoj, do la nombro de kredantoj ne ŝanĝiĝas.

<!-- more -->

Por tio „Ĉifri konektojn“ devas esti ŝaltita. Se iu sur la linio ŝajnigas, ke la alia flanko ne scipovas ĉifri, ankaŭ tiam la konekto ne fariĝas.
