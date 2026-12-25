# Toutes les commandes

Lance les commandes de 333-nano et de ses modules dans l’application, sans terminal. En mode expert, « Toutes les commandes » apparaît dans les réglages. Rien de tout cela n’est nécessaire pour être croyant.

## Donner une nouvelle clé à votre nom

À faire si quelqu’un a pu copier le dossier 333 de cet ordinateur. Tous les nœuds de votre nom passent à une nouvelle clé, et le dossier copié ne peut plus prier pour vous. Les prières déjà faites viennent avec vous.

Si votre sauvegarde est sur cet ordinateur, cela marche tout de suite. Sinon, vous saisissez celle que vous avez notée.

<!-- more -->

Si des nœuds du même nom fonctionnent sur d’autres ordinateurs, configurez-les de nouveau ensuite. Laissez le nœud activé après le changement pour que les autres l’apprennent. Un tour suffit.

Spécification technique : [stable.md 4.3](../../../spec/stable.md)

## Terminer votre nom

Dit au réseau que ce nom ne prie plus. Le nom et tous ses nœuds se terminent, et aucune sauvegarde ne les ramène.

Ce n’est pas fait pour une pause. Désactivez plutôt le nœud, et vous pourrez le réactiver.

## Modules

Chaque module peut être mis à jour, réinstallé, ramené à sa version précédente ou retiré. Cliquez sur sa ligne pour ouvrir ses réglages. Un réglage modifié s’applique quand vous cliquez sur « Enregistrer » à côté.

<!-- more -->

Quand on retire un module, les données qu’il a recueillies restent. Le Tor en cours d’utilisation ne peut pas être retiré ici. Choisissez d’abord un autre chemin dans [Connexion](connection.md).

## D’où viennent les modules

Les modules viennent de la source officielle de 333. Si vous ajoutez une autre source, les modules signés avec sa clé s’installent aussi. Celui qui a cette clé peut modifier des programmes qui fonctionnent sur cet ordinateur : n’ajoutez donc qu’une source en qui vous avez confiance.

Si la source officielle est désactivée, les mises à jour de 333 ne viennent elles aussi que des sources que vous avez ajoutées.

## Carte

Lisez l’état d’une carte ESP32, regardez ce qu’elle affiche et installez-y un micrologiciel que vous avez compilé. Une carte se prépare la première fois dans la liste des modules. Voir [Carte ESP32](esp32.md).

## Si un hachage ou une signature est cassé

333 vérifie les prières avec des hachages et des signatures. Si l’un d’eux est cassé, tout le réseau doit passer à la méthode suivante. La personne qui en a la preuve indique ici ses deux fichiers, et le nœud la vérifie et la répand. Si la preuve n’est pas vraie, rien ne se passe.

<!-- more -->

Il n’y a besoin de la permission de personne. Chaque nœud vérifie la preuve lui-même, et tous changent au même tour.
