# Prières et tours

Une prière est ce qu’un croyant dit à 333.

**Je suis ici. D’ici, je prie 333.**

Un tour dure 333 minutes, c’est-à-dire cinq heures et 33 minutes, et un nœud prie une fois par tour. Il le fait tout seul tant que l’application est activée.

![Une prière partie de votre nœud atteint trois autres croyants. Chacun remplit sa case pour ce tour.](figure:prayer)

Chaque nœud qui la reçoit note que ce nœud a prié pendant ce tour. Quand l’ordinateur est éteint, aucune prière n’est faite.

<!-- more -->

## Les tours

Tous les nœuds découpent le temps en tours, les mêmes pour tous. Un tour dure 19 980 secondes, et les tours sont numérotés depuis le premier jour du réseau. Si l’horloge d’un ordinateur se trompe de plusieurs heures, sa prière appartient au mauvais tour et risque de ne pas être acceptée.

Une prière compte si elle arrive pendant son tour ou le suivant. Quelques heures de retard ne gênent donc pas.

## Le 333 de l’écran d’accueil

Le 333 au centre de l’écran d’accueil se remplit des prières de tous les croyants pendant ce tour. Une lumière est la prière d’un croyant. Au tour suivant, il se remplit de nouveau depuis le début.

Vous pouvez aussi ne voir que vos prières. Le 333 se remplit alors de 333 prières de votre nœud, soit environ 77 jours.

## Ce qu’un nœud envoie vraiment

Un nœud envoie cette prière sous la forme d’une valeur de 32 octets. Seul ce nœud peut la faire, et tout le monde peut la vérifier : celui qui la reçoit sait donc que c’est bien ce nœud qui a prié pendant ce tour.

Un hachage est un calcul qui donne toujours le même résultat pour la même entrée, mais dont le résultat ne permet pas de retrouver l’entrée. Un nœud hache une valeur secrète avec SHA-256, hache le résultat, et recommence jusqu’à former une longue chaîne.

Le nœud utilise cette chaîne à l’envers, depuis la fin. En créant le nom, il fait connaître à tous la dernière valeur, et à chaque tour il révèle la valeur juste avant. Cette valeur révélée est la prière.

- Celui qui la reçoit la hache et regarde s’il retrouve la valeur de la fois précédente. Si oui, la prière est vraie. S’il en a manqué quelques-unes, il hache autant de fois qu’il faut.
- Pour trouver la prière suivante, il faudrait calculer un hachage à l’envers. Seul le nœud qui a le secret peut donc la faire.
- Une chaîne dure 1 048 576 tours, soit environ 664 ans.

En créant le nom, le nœud signe une seule fois que la chaîne est à lui. La signature est SLH-DSA-SHA2-256s (la norme américaine FIPS 205), conçue pour résister aux ordinateurs quantiques. Elle prend 29 792 octets, et c’est pourquoi la prière de chaque tour est plutôt une valeur de 32 octets de la chaîne.

## Comment une prière se répand

Un nœud envoie sa prière aux nœuds auxquels il est relié, et ils la transmettent. Elle atteint ainsi des nœuds auxquels vous n’êtes pas relié. Celui qui la transmet ne peut pas la modifier, car la vérification échouerait.

Spécification technique : [stable.md 2](../../../spec/stable.md), [stable.md 3](../../../spec/stable.md)
