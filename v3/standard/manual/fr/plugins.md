# Extensions <!-- plugins.title -->

Une extension est un seul fichier qui modifie 333. Elle peut ajouter ou changer l’apparence, les réglages, des pages, des outils et le manuel, et retirer ce que vous n’utilisez pas. On les active et on les désactive sur la page « Extensions » du menu.

<!-- more -->

## En activer une

Trois extensions faites par needmoretruth sont fournies avec l’application, désactivées.

- **Anon** se connecte par Tor, pour que les autres croyants ne puissent pas voir votre adresse IP, et donne à 333 une autre apparence.
- **Letters** ajoute une page pour écrire des lettres aux autres croyants.
- **Light 333** ne laisse que ce qu’il faut pour prier.

L’interrupteur agit aussitôt, avec ou sans internet. Une extension qui change votre façon de vous connecter vous montre d’abord ce qui va se passer. Cliquez sur sa carte pour voir ce qu’elle contient, élément par élément, et désactivez seulement ceux que vous ne voulez pas.

## Ajouter un fichier qu’on vous a donné

Déposez le fichier `.333plugin` n’importe où sur la fenêtre. Avant l’ajout, vous voyez ce qui s’ajoute, ce qui change et ce qui disparaît, et vous pouvez désactiver les modules que vous ne voulez pas. Un module désactivé ne s’exécute jamais, pas même une fois.

Ce que fait une extension venue de quelqu’un d’autre est sous votre responsabilité. Prenez-les chez des gens et à des endroits en qui vous avez confiance.

## En désactiver une

Ce qu’elle a changé redevient comme avant. Les réglages que vous avez changés vous-même restent. Si vous avez retiré une extension fournie avec l’application, « Remettre » la fait revenir.

Si une extension a fait passer votre connexion par Tor, 333 reste sur Tor, car au retour d’autres croyants verraient votre adresse IP. Un bouton pour revenir se trouve sur la page des extensions. Si vous avez commencé avec un nouveau nom, votre nom précédent revient aussi. Un nom que vous n’utilisez pas reste sur cet ordinateur, et vous pouvez le reprendre quand vous voulez depuis [Mon nom](name.md).

Quand plusieurs extensions changent la même chose, c’est celle où vous avez cliqué sur « Appliquer celle-ci en premier » qui l’emporte.

## Mises à jour des extensions <!-- plugins.updates -->

Les extensions fournies avec l’application reçoivent leur nouvelle version avec elle. Pour ce qui est plus récent, et pour les extensions faites par d’autres, 333 regarde à son démarrage et toutes les 333 minutes. S’il y a une nouvelle version, l’extension affiche un bouton « Mettre à jour ». Si la fenêtre est fermée, votre ordinateur affiche une notification.

Ce que vous avez activé et désactivé reste tel quel. Si la nouvelle version utilise une autorisation ou une fonction que l’ancienne n’avait pas, 333 vous la montre d’abord et vous demande votre accord.

Si vous désactivez l’interrupteur, 333 n’interroge plus personne de lui-même au sujet des extensions. « Vérifier maintenant » marche toujours.

<!-- more -->

Pour une extension faite par quelqu’un d’autre, 333 regarde à l’adresse que son auteur y a inscrite. Le propriétaire de cette adresse peut voir votre adresse IP, sauf si vous vous connectez par Tor ou un VPN. 333 vous indique l’adresse avant que vous n’ajoutiez l’extension. Il n’accepte qu’une version signée avec la même clé que la vôtre. Une extension sans adresse indique « Se met à jour depuis un fichier seulement. » Pour la mettre à jour, déposez le nouveau fichier sur la fenêtre.

## Installer automatiquement <!-- plugins.auto -->

Les nouvelles versions des extensions s’installent pendant que cette fenêtre est fermée, et une notification vous le dit ensuite. C’est désactivé au départ. Une version qui ajoute une autorisation ou une fonction ne s’installe jamais ainsi, et une extension qui contient un programme ordinaire non plus. Elles vous attendent.

## Version précédente <!-- plugins.back -->

Si une nouvelle version ne vous convient pas, ouvrez la carte de l’extension et cliquez sur « Revenir ». Ce que vous avez activé et désactivé reste tel quel. Ce que l’extension a enregistré reste aussi comme maintenant. 333 ne vous reparle plus de la version que vous avez quittée, seulement de la suivante.

## Ce qu’aucune extension ne peut faire

- Lire les clés ou la sauvegarde de votre nom.
- Ouvrir un site ou un fichier que vous n’avez pas autorisé. Même un site autorisé n’est joint que par le chemin qu’utilise votre nœud.
- Cacher ou changer les lignes qui disent comment vous êtes connecté et si votre adresse IP est visible.
- Désactiver le kill switch ou revenir à une connexion directe sans vous poser précisément la question.

Une extension qui contient un programme ordinaire, c’est autre chose. Comme tout programme de cet ordinateur, elle peut lire vos fichiers et contourner Tor. 333 vous le demande donc à part.

## Retirer ce que vous n’utilisez pas <!-- plugins.features -->

Une fonction que vous retirez disparaît de la fenêtre et ne s’exécute plus. La ligne se trouve sous « Général » dans les réglages, et c’est là aussi que vous remettez les fonctions. Pour en retirer plusieurs à la fois, activez **Light 333**.

## En donner une à quelqu’un

Ouvrez la carte d’une extension et cliquez sur « Enregistrer dans un fichier » pour l’avoir en un seul fichier. L’autre personne l’ajoute sans internet.

Sous « Faites la vôtre », « Enregistrer ce qui est activé en un seul fichier » fait un fichier où chaque interrupteur est comme chez vous. Votre nom, les adresses, l’appartenance et le message n’y sont pas.

## Faites la vôtre <!-- plugins.make.title -->

« Faire une extension » enregistre un dossier avec un exemple et un guide. Donnez le guide à une IA, dites en une phrase ce que vous voulez, et elle fait l’extension pour vous. La fenêtre change chaque fois qu’un fichier du dossier est enregistré.

Spécification technique : [plugins.md 6](../../../spec/plugins.md)
