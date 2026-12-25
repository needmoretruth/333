# Travailler pour le réseau

Un nœud n’envoie pas que sa propre prière, il aide aussi les autres. Les trois tâches sont activées dès le départ, et plus il y a de gens qui les laissent ainsi, plus le réseau est solide. Si vous payez internet à la quantité, vous pouvez les désactiver pour en consommer moins.

<!-- more -->

Même si vous désactivez les trois, ce nœud reste croyant tant que ses prières arrivent. Aider ne donne aucun avantage. Si beaucoup de nœuds les désactivaient, les prières se répandraient lentement et les adresses seraient difficiles à trouver.

Spécification technique : [stable.md 7](../../../spec/stable.md)

## Envoyer mes prières <!-- set.push -->

Envoie votre prière aux nœuds connectés dès qu’un tour commence. C’est activé dès le départ. Sinon, elle attend que d’autres nœuds viennent la chercher.

Laissez-le activé. Autrement, la prière se répand plus tard et risque de ne pas arriver à temps.

<!-- more -->

Une prière doit arriver pendant son tour ou le suivant. Même si ceci est désactivé, les nœuds connectés demandent de temps en temps s’il y a de nouvelles prières et les emportent.

## Transmettre les prières des autres <!-- set.relay -->

Transmet à d’autres nœuds les prières que ce nœud a reçues. C’est activé dès le départ. Les prières atteignent ainsi des croyants qui ne sont pas reliés directement.

S’il est désactivé, le nœud ne donne que sa propre prière et consomme moins de trafic.

<!-- more -->

Un nœud qui transmet une prière ne peut pas la modifier. Il vérifie chacune avant de la transmettre et jette les fausses.

## Répondre aux recherches DHT <!-- set.lookups -->

Quand un autre nœud cherche l’adresse d’un nom, ce nœud lui dit ce qu’il sait. C’est activé dès le départ. Cela aide les nouveaux nœuds à trouver leur chemin.

S’il est désactivé, il ne répond que pour son propre nom.

<!-- more -->

La DHT est un carnet d’adresses que se partagent les nœuds de 333. Les nœuds les plus proches d’un nom gardent son adresse. Ce qu’ils donnent est l’adresse que le nœud de ce nom a lui-même publiée et signée. Voir [Trouver d’autres nœuds](finding.md).

Spécification technique : [entry.md 3](../../../spec/entry.md)
