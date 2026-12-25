# Tenir un point de rencontre <!-- mod.meet -->

Ouvre sur cet ordinateur un serveur qui aide les nouveaux nœuds à en trouver d’autres. Les nœuds passent, laissent leur adresse et prennent celles des autres.

C’est pour quelqu’un qui a un serveur toujours allumé et qui veut que 333 dépende moins d’un seul. Il n’est pas nécessaire pour être croyant. L’adresse du serveur est publique, et il apprend celle de chaque nœud qui passe.

<!-- more -->

## En ouvrir un

Il faut une adresse IP fixe et un port accessible de l’extérieur. Un serveur loué convient mieux qu’un ordinateur derrière la box de la maison. L’adresse se règle en mode expert, dans « Toutes les commandes » : cliquez sur « Gérer » à côté de ce module. Sur un serveur où seul 333-nano fonctionne, faites ainsi.

`333-nano module set meet listen IP:PORT`

Donnez ensuite l’adresse à d’autres croyants. Ils l’ajoutent dans « Points de rencontre », en mode expert.

## Ce qu’il peut faire et ne peut pas faire

- Chaque fiche d’adresse est signée par le nœud qui l’a laissée : le serveur ne peut donc ni en inventer ni en modifier une.
- Il peut en cacher ou choisir lesquelles montrer. C’est pourquoi les nœuds se cherchent par plusieurs chemins.
- Les prières ne passent pas par lui. S’il s’arrête, les nœuds déjà reliés le restent.

L’officiel est `meet.the333.dev:3330`. La façon dont les nœuds l’utilisent est expliquée dans [Trouver d’autres nœuds](finding.md).

Spécification technique : [entry.md 4](../../../spec/entry.md)
