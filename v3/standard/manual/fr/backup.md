# Votre sauvegarde <!-- backup.title -->

Un code qui permet de retrouver le nom 333 de ce nœud sur un autre ordinateur. Il commence par `333backup1`.

![Si un ordinateur tombe en panne, le même nom continue sur un nouveau dès qu’on y saisit le code de la sauvegarde.](figure:backup)

333 n’a ni compte ni réinitialisation de mot de passe. Si cet ordinateur tombe en panne ou se perd, seul ce code vous rend le même nom. L’application le garde sur cet ordinateur, mais cette copie peut disparaître avec lui. Notez-le aussi sur papier, ou mettez-le dans un gestionnaire de mots de passe.

Quiconque a ce code peut utiliser votre nom. Ne le montrez à personne.

<!-- more -->

## Retrouver votre nom

1. Installez 333 Standard sur le nouvel ordinateur et ouvrez-le.
2. Cliquez sur « J’ai une invitation, une sauvegarde ou un fichier de nœud ».
3. Saisissez le code dans « Retrouver votre nom ». Les espaces et les majuscules n’ont pas d’importance.

Il peut falloir quelques minutes pour trouver les traces de votre nom sur le réseau. Cet ordinateur reçoit une nouvelle clé pour le nom. Le code que vous avez noté reste le même et marche toujours. Si 333 fonctionne encore sous ce nom sur l’ancien ordinateur, il s’y arrête.

## Si vous la perdez

333 fonctionne sans la sauvegarde. Votre nœud prie comme avant et reste croyant. Trois choses deviennent impossibles :

- retrouver le nom sur un autre ordinateur
- changer la clé du nom si quelqu’un met la main sur les fichiers du nœud (en mode expert, dans « Toutes les commandes »)
- terminer le nom pour toujours (au même endroit)

Tant que cet ordinateur marche et que la sauvegarde y est enregistrée, vous pouvez la relire dans « Votre sauvegarde ».

## Où elle se trouve <!-- backup.where -->

Choisissez où l’application garde votre sauvegarde. **Enregistrer sur cet ordinateur** convient à la plupart des gens. Elle est rangée avec les fichiers de l’application, à part du dossier du nœud : copier ce dossier ne donne donc pas la sauvegarde.

Choisissez **Enregistrer dans le dossier du nœud** si vous voulez pouvoir tout emporter dans un seul dossier. Si d’autres personnes utilisent cet ordinateur, notez le code et choisissez **Pas sur cet ordinateur**.

<!-- more -->

| Choix | Où se trouve la sauvegarde |
|---|---|
| Enregistrer sur cet ordinateur | `333-backups` dans votre dossier personnel, un fichier par nom |
| Enregistrer dans le dossier du nœud | le fichier `backup` de ce dossier |
| Pas sur cet ordinateur | là où vous l’avez notée |

Seul votre compte utilisateur peut lire ce fichier, et le code qu’il contient n’est pas chiffré. Une personne ou un programme qui entre dans votre compte peut le lire.

## Comment elle est faite

Ce sont 32 octets tirés au hasard par le système d’exploitation, écrits en 68 lettres et chiffres dans un format appelé bech32m. Certains servent de contrôle : si vous en recopiez mal un seul, l’application vous le dit.

Deux sortes de clés sont calculées à partir de ce code. La **clé du nom** sert tous les jours. La **clé de récupération** sert à changer la clé du nom ou à terminer le nom. La nouvelle clé est la suivante calculée à partir du même code, et c’est pourquoi le code ne change pas. Le dossier du nœud ne contient que la clé du nom, et on ne peut en calculer ni la sauvegarde ni la clé de récupération. Si vous avez enregistré la sauvegarde dans le dossier du nœud, quelqu’un qui copie le dossier l’obtient aussi.

Les autres nœuds ne reconnaissent le changement ou la fin d’un nom que si la clé de récupération l’a signé. La signature est SLH-DSA (FIPS 205), une norme du NIST conçue pour résister aux ordinateurs quantiques.

Spécification technique : [stable.md 4.1](../../../spec/stable.md), [stable.md 4.3](../../../spec/stable.md)
