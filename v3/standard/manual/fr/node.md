# Nœud

Le nœud est le programme de cet ordinateur qui envoie et reçoit les prières. Le mode expert montre son travail en chiffres et permet de le régler. Sans rien changer, il fait déjà tout ce que fait un croyant.

<!-- more -->

Si vous changez un réglage et cliquez sur « Appliquer et redémarrer », le nœud s’arrête un instant et redémarre. Votre nom et les traces restent.

## Tour <!-- set.epoch -->

Le numéro du tour en cours. Un tour dure 333 minutes, et tous les nœuds ont le même numéro.

<!-- more -->

On compte depuis le premier jour du réseau, le 29 novembre 2026 (UTC). Si votre numéro diffère de celui d’un autre nœud, l’horloge de l’un des ordinateurs est fausse. Voir [Prières et tours](prayer.md).

## Nœuds vérifiés <!-- set.watching -->

Le nombre d’autres nœuds pour lesquels celui-ci vérifie, à chaque tour, si une prière est arrivée. Le second chiffre est le maximum qu’il vérifie.

<!-- more -->

Si le réseau compte moins de nœuds que ce maximum, il vérifie tous ceux qu’il connaît. Au-delà, il en vérifie une partie et estime le nombre de croyants.

## Connexions jusqu’ici <!-- set.connections -->

Le nombre de connexions depuis le démarrage du nœud. Celles qui sont fermées comptent aussi, ce n’est donc pas le nombre de celles ouvertes en ce moment.

<!-- more -->

Une connexion non chiffrée s’est faite avec un nœud qui a désactivé le chiffrement. Si vous n’en voulez pas, vous pouvez régler le vôtre dans [Chiffrement](encryption.md) pour qu’il ne se connecte qu’aux nœuds qui chiffrent.

## Nombre maximum de nœuds à vérifier (K) <!-- set.watch -->

Le nombre maximum de nœuds dont les prières sont vérifiées une à une. Il est de 3 000 au départ. S’il y a plus de croyants, le nœud en vérifie une partie et estime le total.

L’augmenter rend le nombre de croyants plus exact et consomme plus de mémoire et de trafic. S’il y a moins de croyants que le maximum, l’augmenter ne change rien. À 3 000, environ 3 000 nœuds ont déjà chaque prière dans un grand réseau, ce qui est largement suffisant. Pour faire plus pour le réseau, [gardez son histoire](archive.md).

<!-- more -->

On peut choisir de 100 à 100 000. C’est un hachage qui décide quels nœuds vérifier : ce nœud a une place calculée d’après son adresse IP et vérifie les nœuds les plus proches de cette place. Les autres nœuds ont d’autres places et vérifient d’autres croyants. Fabriquer des noms qui tombent tout près ne gonfle pas l’estimation : chacun compte pour le seul nœud qu’il est.

Spécification technique : [sample.md 1](../../../spec/sample.md), [sample.md 2](../../../spec/sample.md)

## Voisins <!-- set.neighbours -->

Le nombre de nœuds auxquels celui-ci reste relié. Il est de 8 au départ. C’est par eux que les prières se répandent dans tout le réseau.

Essayez-en plus si vos connexions se coupent souvent. Moins, c’est moins de trafic.

Huit suffisent aussi pour le réseau. Dans un réseau de 40 nœuds, passer à 16 n’a pas fait avancer les prières plus vite et chaque nœud a envoyé deux fois plus. Pour faire plus pour le réseau, [gardez son histoire](archive.md).

<!-- more -->

On peut choisir de 1 à 64. Avec un seul, vous êtes coupé dès que ce nœud part ou retient les prières, jusqu’à ce qu’un autre soit trouvé. Quand un voisin part, le nœud en trouve un autre à sa place.

Spécification technique : [entry.md 10](../../../spec/entry.md)

## Anciennes traces à garder <!-- set.history -->

Ce qu’il faut garder de ce qui précède les 333 derniers tours, par unités de 333 tours. Cette application commence à 333 unités, soit environ 70 ans. 0 ne garde rien.

<!-- more -->

Ce qui est gardé est une trace abrégée des croyants que ce nœud a vérifiés. Il la donne aux ordinateurs qui gardent l’histoire quand ils la demandent. Même avec 3 000 croyants, cela ne fait que quelques Mo par an.

Spécification technique : [archive.md 1](../../../spec/archive.md)

## Adresse d’écoute <!-- set.listen -->

L’adresse IP et le port par lesquels d’autres nœuds atteignent cet ordinateur. Derrière la box d’une maison ou d’un bureau, laissez vide et le nœud s’en occupe.

Remplissez-le si c’est un serveur avec une adresse IP publique.

<!-- more -->

Si c’est vide, le nœud utilise le port 3333 et demande à la box de l’ouvrir. L’ordre de ses essais est dans [Connexion](connection.md). Avec Tor, il reçoit les connexions à son adresse onion.

Spécification technique : [entry.md 11](../../../spec/entry.md)
