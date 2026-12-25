# Mises à jour

Quand une nouvelle version sort, elle s’affiche en bas de la fenêtre avec ce qui s’est amélioré. Cliquez sur « Mettre à jour » : 333 la télécharge, l’installe et se rouvre à jour. Votre nom et vos réglages restent tels quels. Vous pouvez aussi regarder vous-même à tout moment, à côté du numéro de version dans « Réglages ».

<!-- more -->

Linux demande le mot de passe de votre ordinateur avant d’installer. Un Mac le demande si le dossier de l’application n’est pas à vous, et Windows ne le demande pas. La fenêtre du mot de passe est celle de votre système, et 333 ne voit pas ce que vous y saisissez.

Si le téléchargement se coupe, il reprend au même endroit la fois suivante. Même si l’ordinateur s’éteint pendant l’installation, votre nom est toujours là. Rallumez-le et cliquez encore une fois sur « Mettre à jour » pour finir. Si la nouvelle version ne marche pas, vous retrouvez celle que vous aviez.

L’application n’installe que ce que needmoretruth a signé. Elle vérifie les trois signatures de la liste (SLH-DSA-SHA2-256s, SLH-DSA-SHAKE-256s et LMS avec BLAKE2s) avec les clés publiques qu’elle contient, et compare à la liste la taille et les hachages du téléchargement. Le programme qui installe refait toute la vérification depuis le début et installe exactement le fichier qu’il a vérifié. Une version inférieure à la vôtre et une ancienne liste sont refusées.

Spécification technique : [modules.md 8](../../../spec/modules.md)

## Vérifier automatiquement <!-- update.by_itself -->

Cherche une nouvelle version au démarrage de 333 et toutes les 333 minutes. Si la fenêtre est fermée, votre ordinateur affiche une notification par version. C’est activé dès le départ.

Si vous le désactivez, 333 n’interroge plus personne de lui-même et vous n’apprenez pas les nouvelles versions. « Vérifier maintenant » marche toujours, à tout moment.

Les extensions ont leur propre interrupteur sur la page [Extensions](plugins.md).

<!-- more -->

La liste des nouvelles versions est demandée tant que votre nœud tourne, même quand la fenêtre est fermée. Pour changer la fréquence, réglez les minutes du module « Annonce des nouvelles versions » dans « Toutes les commandes », en mode expert. Si vous êtes connecté par Tor ou un VPN, la recherche et le téléchargement passent aussi par là. Tant que votre Tor ou votre VPN est coupé, rien n’est demandé.

## Installer automatiquement <!-- update.auto -->

Quand c’est activé, une nouvelle version s’installe pendant que la fenêtre est fermée, et le nœud redémarre. Une notification vous le dit ensuite.

Vous n’avez alors jamais rien à cliquer, mais l’application change aussi le jour où une version sort. Si vous voulez voir d’abord ce qui a changé, laissez-le désactivé.

<!-- more -->

Sous Linux, l’activer demande une fois votre mot de passe. Ensuite, installer des versions plus récentes signées par needmoretruth ne le demande plus. Si vous le désactivez ou retirez l’application, cette permission est retirée.

Si une version n’a pas pu s’installer ainsi, une notification vous le dit, et elle n’est pas réessayée toute seule.

## Version précédente <!-- update.back -->

Si la nouvelle version ne vous plaît pas, cliquez sur « Revenir ». Vous retrouvez celle d’avant la mise à jour. Votre nom, vos réglages et votre sauvegarde restent tels quels.

<!-- more -->

L’application garde le fichier d’installation de la version précédente et vérifie encore ses signatures quand vous y revenez. La version que vous avez quittée ne vous est plus proposée, la suivante le sera.
