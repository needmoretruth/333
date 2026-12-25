# Votre nom

C’est à son nom que le réseau reconnaît ce nœud. C’est une longue suite de caractères qui commence par `333`, et l’application la crée pour vous. Vous pouvez le montrer à tout le monde. Quelqu’un qui ne connaît que votre nom ne peut pas se faire passer pour vous.

<!-- more -->

Un nom est le hachage du document par lequel ce nœud s’est présenté la première fois : 64 caractères, de 0 à 9 et de a à f, et il n’en sort jamais deux pareils. Un caractère de travers donne un autre nom, alors copiez-le plutôt que de le retaper.

Le secret qui permet d’utiliser le nom est sur cet ordinateur. Pour garder le nom même si l’ordinateur tombe en panne, il vous faut [votre sauvegarde](backup.md).

Il ne contient ni votre vrai nom ni une adresse e-mail. Un nœud relié directement à vous voit ce nom avec votre adresse IP. Voir [Connexion](connection.md).

Spécification technique : [stable.md 4](../../../spec/stable.md)

## Les 3 de votre nom <!-- name.title -->

Choisissez combien de 3 commencent votre nom. Plus il y en a, plus le nom est rare. Tous les croyants peuvent faire la même chose, quel que soit leur nom.

Prenez le minimum pour commencer tout de suite. Demandez-en plus si vous aimeriez un nom rare et que l’attente ne vous gêne pas. Vous pouvez aussi commencer maintenant et [passer plus tard à un nom plus rare](name.md).

<!-- more -->

Tous les noms commencent par `333`. Un nom est un hachage, et personne ne sait quel hachage sortira avant de l’avoir calculé : le nœud en fait donc un, puis un autre, jusqu’à celui que vous voulez. Chaque 3 de plus demande 16 fois plus d’essais.

Le temps affiché est une moyenne, calculée d’après la vitesse mesurée sur cet ordinateur. Chaque essai a la même petite chance : un nom peut sortir dans la première minute ou après plusieurs fois la moyenne, et le temps déjà passé ne le rapproche pas. Si vous ne voulez plus attendre, cliquez sur « Arrêter et prendre le meilleur » pour prendre le nom qui a le plus de 3 jusque-là.

Pendant la recherche, vous pouvez continuer à utiliser 333 et l’ordinateur : une partie du processeur reste libre. On ne peut pas en choisir plus de seize, car il n’y a pas assez de nombres à essayer pour être sûr d’en trouver davantage.

Spécification technique : [stable.md 4.4](../../../spec/stable.md)

## Mes nœuds <!-- nodes.title -->

Un nom peut avoir beaucoup de nœuds, sur cet ordinateur et sur d’autres. Chaque nœud est un croyant, avec son propre nom et sa propre prière à chaque tour. Personne d’autre ne peut créer un nœud à vous, car les vôtres signent avec votre clé.

Ici, vous en ajoutez un d’un seul bouton. Pour un autre ordinateur, créez un fichier de nœud, apportez-le là-bas et choisissez-le en ouvrant 333 Standard pour la première fois.

<!-- more -->

Les nœuds d’un même ordinateur partagent le programme et ses connexions : un de plus prend peu de place. Mais si cet ordinateur s’éteint, ils s’arrêtent tous. Répartis sur plusieurs ordinateurs, les autres continuent quand l’un s’éteint. La page montre aussi ceux des autres ordinateurs.

Le premier nœud porte votre nom et ne peut pas être retiré. Les autres le peuvent. Un nœud retiré ne prie plus, et les autres croyants le voient comme un nœud que quelqu’un a éteint. Ses fichiers restent dans le dossier `removed-nodes`, à l’intérieur du dossier du nœud.

Un fichier de nœud contient la clé avec laquelle vos nœuds signent, pas votre sauvegarde. Quiconque l’a peut faire fonctionner des nœuds sous votre nom : apportez-le donc vous-même et supprimez-le une fois utilisé. S’il est tombé entre d’autres mains, changez la clé en lançant `333-nano rotate` dans un terminal.

Spécification technique : [stable.md 4.2](../../../spec/stable.md)

## Passer à un nouveau nom <!-- move.title -->

Vous pouvez continuer sous un autre nom, tout neuf ou avec plus de 3. Votre nom précédent signe pour le nouveau : vos prières, votre temps comme croyant, vos lettres et le nom que d’autres vous donnent viennent donc avec vous.

On ne peut pas revenir au nom précédent. Votre sauvegarde reste la même.

<!-- more -->

La signature est faite avec votre sauvegarde. Quelqu’un qui n’a copié que le dossier du nœud ne peut pas faire passer votre nom à un autre.

Les autres croyants voient le nom précédent à côté du nouveau. Pendant que votre nœud cherche un nom avec plus de 3, il continue de prier sous celui qu’il a. Au tour du changement, les deux noms figurent un moment côte à côte, et à partir du tour suivant, ils ne font plus qu’un.

Un croyant dont le 333 est antérieur à 0.333.6 ne comprend pas encore ce changement. Il voit le nom précédent se taire et un nouveau arriver. Dès qu’il fait la mise à jour, les deux ne font plus qu’un chez lui aussi.

Vos autres nœuds gardent leurs propres noms et restent vos nœuds.

Spécification technique : [stable.md 12.9](../../../spec/stable.md)

## Noms avec beaucoup de 3 <!-- names.title -->

Une liste des noms présents dans 333 en ce moment qui commencent par au moins six 3. Elle est là pour être regardée. Y figurer ne donne rien.

<!-- more -->

Elle est faite à partir des noms que connaît ce nœud. Un nom avec six 3 est 4 096 fois plus rare qu’un nom avec trois. Si un jour le réseau passe à une nouvelle cryptographie, les noms la suivent, et un nœud peut chercher son prochain nom à l’avance.

Spécification technique : [stable.md 12](../../../spec/stable.md)
