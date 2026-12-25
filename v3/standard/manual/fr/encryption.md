# Chiffrement

Empêche les autres de lire ce que les nœuds s’envoient. Une prière est publique, ce n’est pas un secret. Ce qui est caché, c’est avec quels nœuds cet ordinateur échange et ce qui passe entre eux.

<!-- more -->

Le chiffrement ne cache pas votre adresse IP. Pour cela, choisissez Tor ou un VPN dans [Connexion](connection.md).

## Chiffrer les connexions <!-- set.encrypt -->

Chiffre ce qui passe entre ce nœud et les autres. C’est activé dès le départ. Sinon, votre fournisseur d’accès à internet ou quelqu’un sur le même Wi-Fi peut lire ce qui passe.

Il n’y a presque aucune raison de le désactiver. Certains le font pendant des essais, pour regarder le trafic.

<!-- more -->

Au début d’une connexion, ses clés sont convenues de deux façons utilisées ensemble.

- X25519, l’échange de clés très répandu aujourd’hui, dans le protocole Noise sous le nom `Noise_NX_25519_ChaChaPoly_SHA256`.
- ML-KEM-768, conçu pour résister aux ordinateurs quantiques.

Même si l’une des deux est cassée, l’autre suffit à rendre le contenu illisible. Quelqu’un qui surveille la ligne peut voir qu’un nœud 333 fonctionne à cette adresse, combien il envoie et quand.

Si l’autre nœud a désactivé le chiffrement, cette connexion n’est pas chiffrée. Pour les refuser, activez le réglage suivant.

Spécification technique : [stable.md 5.1](../../../spec/stable.md)

## Seulement les nœuds qui chiffrent <!-- set.only -->

Refuse les nœuds dont le chiffrement est désactivé. Activez-le si vous voulez que ce nœud n’utilise jamais de connexion non chiffrée.

Il y a un peu moins de nœuds auxquels se connecter. Leurs prières arrivent par d’autres nœuds, et le nombre de croyants ne change donc pas.

<!-- more -->

Il faut que « Chiffrer les connexions » soit activé. Si quelqu’un sur la ligne fait croire que l’autre côté ne sait pas chiffrer, la connexion ne se fait pas non plus.
