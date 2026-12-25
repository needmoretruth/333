# Trouver d’autres nœuds

Aucun serveur central n’a la liste de ceux qui sont dans 333 : un nœud trouve donc les autres lui-même. Il emprunte plusieurs chemins à la fois, et si l’un est bloqué, les autres marchent encore. La plupart des ordinateurs se connectent tout seuls sans rien changer.

<!-- more -->

| Chemin | Qui apprend votre adresse IP |
|---|---|
| Les nœuds déjà rencontrés | ces nœuds |
| Le réseau local | les appareils sur la même box |
| La DHT de 333 | les nœuds 333 interrogés |
| La DHT de BitTorrent | les nœuds BitTorrent interrogés |
| Les points de rencontre | ce serveur |

Une DHT est un carnet d’adresses réparti sur de nombreux ordinateurs. Pour trouver un nom, le nœud interroge des ordinateurs de plus en plus proches de ce nom, jusqu’à ce que l’un d’eux ait l’adresse. Avec Tor, les chemins qui montreraient votre adresse sont désactivés.

D’où que vienne une adresse, le nœud vérifie lui-même que l’autre côté est sur le même réseau 333. Celui qui a donné l’adresse ne peut pas l’entraîner sur un autre réseau.

Spécification technique : [entry.md 1](../../../spec/entry.md)

## Chercher sur ce réseau local <!-- set.nearby -->

Trouve les nœuds sur la même box. C’est activé dès le départ. Si 333 fonctionne sur plusieurs ordinateurs chez vous, ils restent reliés entre eux même quand internet est coupé.

Les appareils de ce réseau peuvent voir que 333 fonctionne sur cet ordinateur. Désactivez-le si vous préférez ne pas le montrer au bureau ou au café.

<!-- more -->

Il envoie un court signal sur le port UDP 3333 à tout ce qui se trouve sur le réseau local. Il ne va pas au-delà de la box. Avec Tor, il est désactivé.

Spécification technique : [entry.md 5](../../../spec/entry.md)

## Points d’entrée de la DHT de 333 <!-- set.seeds -->

Les nœuds à interroger en premier quand celui-ci entre dans le carnet d’adresses (la DHT) que se partagent les nœuds de 333. Ce champ est vide en général. Remplissez-le si vous voulez entrer par un nœud que vous connaissez.

<!-- more -->

Une fois entré, il se souvient des nœuds rencontrés et n’a plus besoin de ceux-ci. La DHT fonctionne comme Kademlia, avec 16 nœuds par seau. Une recherche suit quatre chemins séparés, et si l’un donne de fausses réponses, les autres la trouvent quand même.

Spécification technique : [entry.md 3](../../../spec/entry.md)

## DHT de BitTorrent <!-- set.mainline -->

Emprunte le carnet d’adresses public de BitTorrent, le réseau d’échange de fichiers, pour trouver des nœuds 333 éloignés. C’est activé dès le départ. Les nœuds peuvent ainsi se trouver même si tous les serveurs de 333 s’arrêtent.

D’autres ordinateurs de ce carnet apprennent que 333 fonctionne à cette adresse IP. Si vous ne le voulez pas, désactivez-le. Aucun fichier n’est échangé.

<!-- more -->

Cette DHT s’appelle Mainline et elle est décrite dans BEP 5. Toutes les 25 minutes environ, le nœud annonce son adresse sous une valeur fixée par 333 et reçoit les autres adresses qui s’y trouvent. Dans un bureau ou une école qui bloque les torrents, ce trafic peut être bloqué ou remarqué. Avec Tor, il est désactivé.

Spécification technique : [entry.md 6](../../../spec/entry.md)

## Autres nœuds de la DHT de BitTorrent <!-- set.mainline_nodes -->

D’autres endroits à interroger pour entrer dans le carnet d’adresses de BitTorrent, en plus de ceux fournis. Ce n’est utile que sur un réseau qui bloque ceux-ci. Ce champ est vide en général.

<!-- more -->

Ceux fournis sont `dht.transmissionbt.com:6881`, `router.bittorrent.com:6881` et `dht.libtorrent.org:25401`. Ils ne sont pas tenus par 333.

## Points de rencontre <!-- set.meet -->

Des serveurs où les nœuds laissent leur adresse et prennent celles des autres. Ajoutez-en un ici pour utiliser le serveur d’un autre croyant. Si c’est vide, celui fourni est utilisé.

Un serveur que vous consultez apprend l’adresse de ce nœud.

<!-- more -->

Il apprend l’adresse et l’heure de votre passage. Les prières ne passent pas par lui. Chaque fiche d’adresse est signée par son nœud, et le serveur ne peut donc pas en inventer. Avec Tor, le nœud y lit seulement et n’y laisse pas d’adresse. Pour en ouvrir un, voir [Tenir un point de rencontre](meeting-point.md).

Spécification technique : [entry.md 4](../../../spec/entry.md)

## Utiliser ceux fournis <!-- set.defaults -->

Utilise le point de rencontre et les nœuds de la DHT de BitTorrent fournis avec l’application. C’est activé dès le départ. S’il est désactivé, seuls ceux que vous avez ajoutés servent, et s’il n’y en a aucun, le nœud risque de ne trouver personne au loin.

Désactivez-le si vous ne voulez pas que le serveur fourni apprenne votre adresse et que vous connaissez d’autres nœuds.

<!-- more -->

Le point de rencontre fourni est `meet.the333.dev:3330`, l’officiel. Même si ceci est désactivé, le nœud se connecte à ceux déjà rencontrés et à ceux du réseau local.

## Fichier d’adresses <!-- set.contacts -->

Un fichier d’adresses de nœuds auxquels se connecter en premier. Si un autre croyant vous en a donné un, indiquez où il se trouve. Sinon, laissez tel quel.

<!-- more -->

C’est un fichier texte avec une adresse par ligne, `IP:PORT` ou `NAME@IP:PORT`. S’il y a un nom, le nœud vérifie que c’est bien ce nom qui répond à cette adresse.

Spécification technique : [entry.md 7](../../../spec/entry.md)

## Nœuds à joindre en premier <!-- set.direct -->

Des nœuds à essayer avant de chercher ailleurs. Saisissez un autre de vos ordinateurs ou le nœud d’un ami pour rester relié à lui.

<!-- more -->

Ce que vous saisissez va dans le fichier d’adresses, un par ligne, `IP:PORT` ou `NAME@IP:PORT`. Si une adresse IP change, il faut saisir la nouvelle.

Spécification technique : [entry.md 7](../../../spec/entry.md)
