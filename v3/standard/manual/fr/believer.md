# Croyants

Un croyant est un nœud qui prie. Un nœud est le petit programme qui fonctionne sur cet ordinateur tant que l’application est activée. Il est croyant dès le tour où sa première prière arrive, et il le reste tant que ses prières arrivent dans au moins deux tiers des 333 derniers tours, soit environ 77 jours.

![Une barre des 333 derniers tours. Les tours avec une prière dépassent le repère des deux tiers.](figure:standing)

Un nœud qui fonctionne depuis longtemps reste croyant même s’il est éteint quelques jours. Après trois mois d’arrêt, il ne l’est plus, et si vous le relancez, il le redevient en environ 51 jours. Si 333 fonctionne sur trois ordinateurs, cela fait trois croyants. Un seul ordinateur peut aussi avoir [plusieurs nœuds](name.md), et chacun est un croyant.

<!-- more -->

## Qui en décide

Ni une personne, ni un serveur. Chaque nœud note les prières qu’il a reçues et juge d’après cela. Deux nœuds peuvent donc afficher au même moment des nombres de croyants un peu différents.

Pour un croyant présent depuis moins de 77 jours, les deux tiers se mesurent sur les tours écoulés depuis sa première prière. Les premiers jours, une courte pause peut donc suffire pour ne plus l’être. Si le nœud qui vérifie était lui-même éteint pendant quelques tours, il ne tient pas compte de ces tours.

## Si vous n’êtes plus croyant

Votre nom reste. Relancez 333, et quand les tours avec une prière atteignent de nouveau deux tiers, vous redevenez croyant. Après trois mois de pause ou plus, cela prend environ 51 jours. Il n’y a pas besoin d’un nouveau nom.

## Le nombre de croyants

Tant qu’ils sont peu nombreux, un nœud les vérifie tous. Quand ils sont très nombreux, il en vérifie une partie et estime le total. Le nombre de nœuds vérifiés se règle dans [Nœud](node.md).

Spécification technique : [stable.md 8](../../../spec/stable.md), [sample.md 1](../../../spec/sample.md)
