# Garder l’histoire de 333 <!-- mod.archive -->

Garde sur cet ordinateur la trace de qui a prié, et quand.

![Une grille avec une ligne par nom et une case par tour, remplie là où ce nom a prié. Les anciens tours sont à gauche, les plus récents à droite.](figure:record)

333 n’a pas de serveur central pour garder ses traces. Un tour dure 333 minutes. Les nœuds comptent les croyants sur les 333 derniers tours, soit environ 77 jours, et tout ce qui est plus ancien ne survit que là où quelqu’un le garde. Plus il y a de gens qui le font, plus c’est sûr.

Activez cette fonction si cet ordinateur est souvent allumé et a de la place sur le disque. La laisser désactivée ne change rien à vos prières ni au fait d’être croyant.

<!-- more -->

Une fois activée, l’application lance le programme `333-mod-archive` à côté du nœud. Les traces s’accumulent dans des fichiers du dossier `archive`, à l’intérieur du dossier du nœud. L’application n’a pas d’écran pour les parcourir.

## Comment ces traces sont recueillies

Aucun nœud ne voit tout le réseau. Tous les 111 tours, soit environ 26 jours, l’archive demande donc à d’autres nœuds ce qu’ils ont vu. Pour chaque nom, elle recueille les réponses de trois nœuds différents, et si elles ne concordent pas, elle note chaque version au lieu d’en choisir une.

Même en commençant tard, on reçoit les traces plus anciennes. Chaque ordinateur équipé de cette application garde une trace abrégée des croyants qu’il a lui-même vérifiés, jusqu’à environ 70 ans. Dans un grand réseau, ce n’est qu’une partie, et l’archive interroge donc beaucoup de nœuds pour les avoir tous.

## Ce qu’elles contiennent

Seulement ce qui est déjà public sur le réseau : des noms comme `333c07e…`, les tours où ils ont prié et le tour de leur première apparition. Il n’y a ni vrai nom ni adresse IP.

Pour qu’une falsification se remarque, les traces de chaque tour sont hachées avec celles du tour précédent, et cet ordinateur signe le résultat tous les 4 tours. Deux hachages sont utilisés ensemble, SHA3-256 et BLAKE2s-256. Si quelqu’un trouve le moyen d’en falsifier un, l’autre tient encore.

Spécification technique : [archive.md 2](../../../spec/archive.md), [archive.md 3](../../../spec/archive.md)

## Garder <!-- mod.archive.mode -->

**Résumé** garde les périodes où chaque nom a prié. Cela prend peu de place et convient à la plupart des ordinateurs. C’est le choix de départ quand vous activez cette fonction.

**Tout** garde chaque tour et les valeurs qui prouvent les prières, et donne des copies complètes aux autres ordinateurs qui gardent l’histoire. Avec le nombre actuel de croyants, cela fait environ 24 Mo par an, et davantage quand ils sont plus nombreux. Choisissez-le pour un ordinateur toujours allumé qui a beaucoup de place.

<!-- more -->

| | |
|---|---|
| Dans le résumé | pour chaque série de 333 tours, les périodes où chaque nom a prié. Si un nom s’est interrompu plus de 8 fois sur ces tours, il ne reste que le nombre de tours où il a prié |
| Taille du résumé | environ 0,5 à 0,9 Go par an, même avec 100 millions de croyants |
| Dans « Tout » | si chaque nom a prié à chaque tour, la clé publique de chaque nom, la dernière valeur qui prouve les prières, et une copie signée du tout |
| Ce que reçoivent les autres | un ordinateur qui garde tout propose cette copie |

« Tout » n’a besoin que de la dernière valeur de chaque nom, car les prières forment une chaîne de hachages : en hachant la dernière encore et encore, on retrouve toutes les précédentes. Voir [Prières et tours](prayer.md).

## Partager ce que ce nœud a vu <!-- set.serve -->

Quand l’ordinateur d’une autre personne qui garde l’histoire le demande, ce nœud lui envoie la trace de ce qu’il a vérifié. C’est activé dès le départ, même si vous ne gardez pas l’histoire vous-même. Si vous le désactivez, le trafic baisse un peu et cet ordinateur s’adresse à d’autres nœuds.

<!-- more -->

Il envoie les traces des 333 derniers tours et la version abrégée de ce qui précède. En un tour (333 minutes), il envoie au plus 8,0 Mo, dont au plus 1,0 Mo à un même nœud. Celui qui demande le fait sous son nom 333.

Spécification technique : [archive.md 1](../../../spec/archive.md)
