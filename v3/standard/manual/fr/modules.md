# Autre module <!-- mod.install -->

Un module est un petit programme qui ajoute quelque chose à 333. C’est ici qu’on ajoute des modules faits par d’autres.

Un module fonctionne avec vos droits et peut donc lire et modifier vos fichiers. N’en ajoutez un que si vous faites confiance à la personne qui l’a fait. Pour utiliser 333, il n’y en a pas besoin.

<!-- more -->

## Deux façons d’en ajouter un

- **Par son nom, depuis une source.** Une source est une adresse web qui propose des modules et leur liste signée. L’officielle est fournie. Pour une autre, saisissez son adresse et sa clé.
- **Depuis un fichier.** Saisissez le chemin du module que vous avez téléchargé. Sa liste signée doit être dans le même dossier.

Une clé commence par `333key:1:`. Demandez-la à la personne qui tient la source. Si l’adresse et la clé viennent de la même fausse publication, vérifier la signature ne sert à rien.

## Ce qui est vérifié et ce qui ne peut pas l’être

Avant de lancer un module, le nœud vérifie la signature de la liste et le hachage du fichier. Cela montre que c’est bien le fichier publié par son auteur. Cela ne montre pas que le module ne fait rien de mal.

Les modules fonctionnent à part du nœud, chacun dans son processus. Si l’un s’arrête, le nœud le relance. Les prières partent même sans aucun module.

Spécification technique : [modules.md 3](../../../spec/modules.md), [modules.md 4](../../../spec/modules.md)
