# Lettres <!-- mod.mail -->

Écrivez à n’importe quel croyant dont vous connaissez le nom 333 et lisez sa réponse. Si son ordinateur est éteint, les ordinateurs d’autres croyants gardent votre lettre scellée et la remettent quand il se rallume.

L’autre personne doit aussi avoir activé les lettres. Si ce n’est pas encore le cas, ce que vous écrivez attend et part quand elle le fait. Votre ordinateur doit alors être allumé.

Tant que les lettres sont activées, votre ordinateur garde aussi les lettres scellées des autres. Il prête pour cela jusqu’à 256 Mo, ce qui se change dans les réglages des lettres.

<!-- more -->

## Où en est la lettre

| | |
|---|---|
| Envoi | Recherche d’un autre ordinateur pour la garder. Laissez 333 activé. |
| En route | Un autre ordinateur l’a. Vous pouvez éteindre le vôtre. |
| Arrivée | L’ordinateur de l’autre personne l’a ouverte. Cela ne dit pas si elle a été lue. |
| En attente | La personne n’a pas activé les lettres, ou vous ne le savez pas encore. |

Un ordinateur garde une lettre 30 jours. Si elle n’est pas arrivée d’ici là, votre nœud la renvoie quand il est allumé, et abandonne après 180 jours. Si l’autre personne a désactivé « Dire qu’elle est arrivée », la lettre reste en route même quand elle est arrivée.

Les photos et les fichiers partent aussi en lettre, jusqu’à environ 15 Mo chacun.

## Les gens que vous ne connaissez pas

Les lettres d’un nom à qui vous n’avez jamais écrit et que vous n’avez pas accepté arrivent à part. Acceptez-le ou répondez, et les suivantes vont dans votre liste. Si vous bloquez un nom, ses lettres et ses publications disparaissent d’ici, et il n’en sait rien.

La marque à côté d’un nom dit s’il est croyant, d’après les prières que votre propre nœud a vues. Un nom qui n’est pas croyant peut aussi écrire. Si vous ne voulez voir que des croyants, réglez cela dans les réglages des lettres.

## Écrire à tout le monde

Une publication peut être lue par toute personne qui a activé les lettres, et le nom 333 qui l’a écrite s’affiche à côté. Les ordinateurs se recopient les publications : une fois envoyée, elle ne peut donc pas être retirée. Après 30 jours, elle n’est plus transmise.

## Qui peut voir quoi

- **Ce que dit une lettre.** Seuls peuvent l’ouvrir l’ordinateur qui l’a écrite et celui à qui elle est destinée.
- **Les ordinateurs qui gardent une lettre.** Ils voient sa taille, son jour et le moment où elle leur est parvenue. Ils ne voient ni de qui elle vient, ni pour qui elle est.
- **Le premier ordinateur à qui vous la confiez.** Il voit l’adresse IP de l’ordinateur qui la lui a donnée. Il ne peut pas savoir si vous l’avez écrite ou si vous la transmettez. Avec Tor, il ne voit pas non plus l’adresse.
- **Votre fournisseur d’accès à internet.** Il peut voir que quelque chose de la taille d’une lettre est sorti sans être entré auparavant. Tor cache où cela va, mais pas que quelque chose est parti.
- **Que vous utilisez les lettres.** C’est public. N’importe qui peut voir que votre nom les a activées.
- **Quelqu’un qui prend cet ordinateur.** Il peut lire les lettres que vous avez reçues et envoyées. Celles que vous avez supprimées ne sont plus là.

**Quand les croyants sont peu nombreux**, il est plus facile de deviner. S’ils sont quatre, une lettre vient forcément de l’un des trois autres. Quelqu’un qui sait quand les lettres ont circulé et quand chacun était devant son ordinateur peut deviner qui a répondu à qui. Ce qui a été écrit reste scellé. Plus il y a de croyants, plus c’est difficile à deviner.

## Comment elle est scellée

Chaque lettre est scellée avec ML-KEM-1024 et X25519 ensemble, et il faudrait casser les deux pour l’ouvrir. Le nœud du destinataire crée une nouvelle clé chaque jour et détruit l’ancienne après 30 jours. Même si l’ordinateur est volé par la suite, les lettres scellées que quelqu’un avait copiées avant restent fermées.

Spécification technique : [messages.md 4](../../../spec/messages.md), [messages.md 6](../../../spec/messages.md), [messages.md 11](../../../spec/messages.md)
