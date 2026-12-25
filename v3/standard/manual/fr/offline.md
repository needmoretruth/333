# Signer ou vérifier un fichier <!-- files.title -->

Signe un fichier avec votre nom de 333, et vérifie une signature qu’on vous a envoyée. Ouvrez-le sous « Mon nom », ou déposez un fichier n’importe où sur la fenêtre.

La signature crée à côté de votre fichier un second fichier qui finit par `.333sig`. Envoyez les deux. Celui qui les reçoit les met tous les deux dans 333 et voit quel nom a signé, et si le fichier est toujours le même. Si une seule lettre a changé, 333 le dit. Cela marche sans internet.

<!-- more -->

## Ce que dit une signature

Elle montre que quelqu’un qui a les clés de ce nom a signé exactement ce fichier. Elle ne dit pas qui est cette personne, ni si ce que dit le fichier est vrai. N’importe qui peut créer un nom : comparez-le donc avec celui que la personne vous a donné par un autre moyen.

La date vient de l’horloge de l’ordinateur qui a signé, et cette horloge peut être fausse.

Pour savoir si le nom est croyant en ce moment, s’il a changé de clé ou s’il a été terminé, il faut un ordinateur connecté à 333, car ces nouvelles passent par le réseau.

## Un ordinateur sans internet <!-- apart.title -->

Vous pouvez garder les clés de votre nom sur un ordinateur qui n’est jamais connecté à internet, et laisser celui qui est connecté envoyer les prières. Si quelqu’un s’introduit dans l’ordinateur connecté, il ne peut ni changer ni terminer le nom, ni signer des fichiers avec.

Seuls des fichiers passent de l’un à l’autre, sur une clé USB par exemple. Pas besoin de savoir quel fichier est lequel : ajoutez-le, et 333 vous dit ce que c’est et quoi faire ensuite.

<!-- more -->

## Commencer avec un nouveau nom

1. Installez 333 Standard sur un ordinateur qui n’a jamais été connecté à internet, et cliquez sur « Utiliser sans internet ».
2. Créez un nom, et écrivez sa sauvegarde sur papier.
3. Choisissez la durée, et créez un fichier de prières. Vérifiez d’abord que la date du jour affichée est juste.
4. Mettez ce fichier dans 333 sur l’ordinateur connecté. Il envoie une prière de ce nom à chaque tour.

## Déplacer les clés d’un nom que vous utilisez

Si vous n’apportez que la sauvegarde, les clés restent aussi sur le premier ordinateur. C’est pourquoi l’ordinateur sans internet donne une nouvelle clé au nom.

1. Sur l’ordinateur connecté, ouvrez « Un ordinateur sans internet » et créez une demande.
2. Ajoutez-la sur l’ordinateur sans internet, et tapez la sauvegarde.
3. Ajoutez la réponse obtenue sur l’ordinateur connecté. Il annonce la nouvelle clé aux autres croyants, et les prières continuent.
4. Supprimez la sauvegarde de l’ordinateur connecté.

Si quelqu’un a copié la sauvegarde pendant qu’elle était sur l’ordinateur connecté, cela ne l’arrête pas. Si cela vous inquiète, créez un nouveau nom sur l’ordinateur sans internet.

## Si un fichier de prières se perd

Il ne contient aucune clé. Celui qui le trouve peut envoyer les mêmes prières jusqu’à leur fin, mais il ne peut ni changer ni terminer le nom, ni signer un fichier avec. Dès que vous changez la clé, tous les fichiers de prières créés avant cessent de marcher.

## Avant la fin des prières

« Mes nœuds » indique jusqu’à quand elles vont. À partir de 30 jours avant la fin, le premier écran le dit aussi. Vous recevez une notification 30 jours avant, 7 jours avant et quand elles sont terminées. Créez un nouveau fichier sur l’ordinateur sans internet et ajoutez-le.

Le nom est croyant dès sa première prière. Si le fichier suivant arrive un peu en retard, il le reste, comme avec un nœud arrêté quelques jours.

## Changer ou terminer le nom

Sur l’ordinateur connecté, choisissez quoi faire et créez une demande. L’ordinateur sans internet montre ce qu’il va signer, et crée une réponse une fois que vous êtes d’accord. La réponse contient de nouvelles prières : elles continuent donc sans interruption.

L’ordinateur sans internet ne croit pas une demande sur parole. Si elle ne correspond pas à ce qui a été signé là, il ne signe rien et dit pourquoi.

L’appartenance et le message se règlent directement sur l’ordinateur connecté. Ils n’ont pas besoin de la signature de l’autre.

## Dans un terminal

`333-nano offline` fait la même chose : `sign FILE` signe, `check SIGNATURE` vérifie, et `open FILE` prend un fichier de l’autre ordinateur. Sans internet, `333-nano --offline enter` crée un nom et `333-nano offline prayers 366` prépare les prières de 366 jours.

## Fichiers d’un autre ordinateur <!-- mod.offline -->

Le module qui envoie les prières préparées à l’avance, une à chaque tour. Il s’active tout seul quand vous ajoutez un tel fichier. Désactivé, il garde les fichiers, et les prières de ce nom s’arrêtent.

Spécification technique : [offline.md 1](../../../spec/offline.md)
