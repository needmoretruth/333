# Connexion <!-- way.title -->

Choisissez comment votre nœud se connecte aux autres croyants. Par les trois chemins, il prie de la même façon et il est croyant de la même façon. Prenez celui qui vous plaît. Vous pourrez en changer plus tard.

![Le chemin de votre nœud à un autre croyant. En direct, il va tout droit. Par Tor, il passe par des serveurs Tor du monde entier. Par un VPN, il passe par votre VPN.](figure:ways)

- **Directe** : le plus rapide, et il n’y a rien à configurer. C’est une connexion ordinaire, comme pour un site web.
- **Tor** passe par plusieurs endroits et cache votre adresse IP. Le chemin est plus long, donc plus lent.
- **VPN** utilise le VPN que vous avez déjà.

<!-- more -->

Une adresse IP est le numéro qui identifie votre connexion internet. Un site web que vous visitez la voit, et dans une connexion directe, le nœud d’en face la voit aussi. Ce numéro indique votre fournisseur d’accès à internet et à peu près votre région. Il n’indique ni votre nom ni votre rue.

Ce que voit votre fournisseur d’accès dépend du chemin. En direct, il peut savoir que 333 fonctionne à cette adresse. Avec Tor, il sait seulement que vous êtes connecté à Tor, et avec un VPN, que vous êtes connecté à un VPN. Votre fournisseur sait aussi à quel client appartient l’adresse.

Votre choix reste en place jusqu’à ce que vous le changiez. Si Tor ou le VPN se coupe, 333 s’arrête aussi et attend son retour. C’est le kill switch, expliqué plus bas.

Dans une connexion directe, le nœud d’en face voit votre nom 333 avec votre adresse IP. Si vous passez du direct à Tor, votre adresse est cachée à partir de là, mais des nœuds d’avant peuvent avoir gardé l’ancienne. Si vous passez de Tor au direct, d’autres sauront que ce nom correspond à votre adresse IP. Pour garder le nom et l’adresse séparés, choisissez Tor ou le VPN au moment de créer le nom et gardez ce chemin.

## Directe <!-- way.direct -->

Vous relie directement aux autres croyants. C’est le plus rapide des trois chemins et il n’y a rien à configurer. C’est une connexion ordinaire, comme pour un site web : l’autre côté voit donc votre adresse IP, comme le ferait un site.

Choisissez-le pour commencer tout de suite avec la connexion internet que vous avez.

<!-- more -->

Une fois lancé, le nœud fait ceci :

1. Il cherche des nœuds : ceux qu’il connaît déjà, ceux qui sont sur la même box, ceux de la DHT de 333, de la DHT de BitTorrent et des points de rencontre, tout à la fois. Chacun est expliqué dans [Trouver d’autres nœuds](finding.md).
2. Il reste connecté à 8 nœuds et échange des prières avec eux.
3. Il demande à votre box d’ouvrir le port 3333 pour que d’autres nœuds puissent l’atteindre. Il essaie UPnP IGD, puis PCP, puis NAT-PMP. Si la box refuse, un nœud déjà connecté au vôtre fait signe aux deux, au vôtre et au nouveau, et ils se connectent l’un à l’autre au même instant.

Ce qui passe est [chiffré](encryption.md). Votre fournisseur d’accès peut savoir que 333 fonctionne à cette adresse, combien il envoie et quand.

Spécification technique : [entry.md 11](../../../spec/entry.md), [stable.md 5.1](../../../spec/stable.md)

## Par Tor <!-- way.tor -->

Passe par plusieurs serveurs Tor du monde entier. Les autres croyants ne peuvent pas découvrir votre adresse IP. Tor est déjà dans l’application et il n’y a rien à installer.

Choisissez-le pour garder séparés votre nom 333 et votre adresse IP. La première connexion prend une à deux minutes, et comme le chemin est plus long, tout est plus lent qu’en direct. Dans un pays qui bloque Tor, ajoutez un pont.

<!-- more -->

Le Tor de l’application est Arti, la version en Rust écrite par le projet Tor lui-même. Avec lui, le nœud ouvre un service onion : une adresse qui finit par `.onion`, que l’on n’atteint que dans Tor et qui ne montre aucune adresse IP. Les autres nœuds ne voient que cette adresse.

- Chaque connexion sortante passe par Tor, avec un circuit à part pour chaque nœud.
- Les noms de serveurs aussi sont résolus dans Tor.
- Le signal qui cherche des nœuds sur votre réseau domestique et la DHT de BitTorrent sont désactivés, car les deux montreraient votre adresse.
- Aux points de rencontre, ces serveurs où les nœuds laissent leurs adresses, il prend celles des autres et ne laisse pas la vôtre.
- Quand le kill switch est activé, le nœud ne se connecte à rien avant que Tor soit prêt.

Tor cache votre adresse IP. [Votre nom](name.md), vos prières, et l’appartenance et le message que vous avez choisis se voient comme par n’importe quel autre chemin.

**Les ponts.** Un pont est une entrée de Tor qui n’est sur aucune liste publique. Si Tor est bloqué là où vous êtes, cliquez sur « Tor est-il bloqué là où vous êtes ? » et collez des lignes de pont prises sur bridges.torproject.org. Les ponts obfs4, webtunnel, meek et snowflake marchent tous sans rien installer. Si vous ne savez pas lequel il vous faut, collez les lignes telles que vous les avez reçues.

obfs4 donne au trafic l’air d’octets tirés au hasard, et webtunnel, d’une visite sur un site web. meek passe par les serveurs d’une grande entreprise de cloud, et snowflake par les navigateurs de volontaires. Le programme `lyrebird` s’occupe d’obfs4, de webtunnel et de meek, et `snowflake-client` de snowflake. Les deux sont dans l’application.

Spécification technique : [modules.md 5](../../../spec/modules.md)

## Par un VPN <!-- way.vpn -->

Utilise le VPN que vous avez déjà. Les autres croyants voient l’adresse du VPN. Si le VPN se déconnecte, 333 s’arrête, et il reprend quand le VPN revient.

Choisissez-le si votre VPN est toujours activé. L’entreprise du VPN peut voir votre adresse et que vous vous connectez à 333. L’application ne fournit pas de VPN.

<!-- more -->

Un VPN ajoute à votre ordinateur une connexion réseau (une interface) nommée par exemple `wg0` ou `tun0`, ou du nom de l’entreprise du VPN. 333 n’envoie que par celle que vous choisissez, quel que soit le chemin de vos autres programmes.

- Sous Linux et macOS, chaque connexion de 333 est attachée à cette interface. Sous Windows, il n’envoie que depuis l’adresse de cette interface.
- Les noms de serveurs sont résolus à travers le VPN auprès de 9.9.9.9 (Quad9) et de 1.1.1.1 (Cloudflare). Le serveur DNS réglé sur votre ordinateur pourrait se trouver hors du VPN et n’est donc pas utilisé.
- Si vous choisissez le réseau de votre domicile ou de votre bureau au lieu d’un VPN, les autres voient votre vraie adresse. La fenêtre vous prévient quand une connexion n’a pas l’air d’un VPN.

## Kill switch <!-- kill -->

Si Tor ou votre VPN se coupe, 333 s’arrête aussi et se reconnecte tout seul à son retour. Le kill switch est activé dès le départ.

S’il est désactivé, 333 se connecte en direct pendant ce temps. Désactivez-le si ne manquer aucune prière compte plus pour vous que cacher votre adresse IP. Tant que 333 est connecté en direct, d’autres croyants peuvent voir votre nom avec votre adresse IP.

<!-- more -->

Avant de passer en direct, il attend un peu pour qu’une brève coupure ne montre pas votre adresse : 10 secondes avec un VPN, 20 avec un Tor qui était connecté, et 3 minutes avec un Tor qui se connecte pour la première fois. Quand Tor ou le VPN revient, 333 reprend ce chemin.

Pendant ce temps, votre nœud ne se connecte que vers l’extérieur. Il n’accepte pas de connexion venue du dehors, et le signal qui cherche des nœuds sur votre réseau domestique et la DHT de BitTorrent restent désactivés.

Il n’est désactivé que pour le chemin choisi en ce moment. Si vous en choisissez un autre, le kill switch est de nouveau activé. Si vous l’activez pendant que 333 est connecté en direct, toutes les connexions directes se ferment aussitôt. Si le fichier qui contient ce réglage est perdu ou abîmé, il compte comme activé.

Si vous utilisez Tor à travers un VPN et que seul Tor se coupe, 333 continue par le VPN.

Spécification technique : [modules.md 4](../../../spec/modules.md)

## Tor par un VPN <!-- tor.vpn -->

Fait passer votre connexion à Tor dans votre VPN. Votre fournisseur d’accès sait seulement que vous êtes connecté à un VPN, et l’entreprise du VPN sait que vous êtes connecté à Tor.

Activez-le si votre VPN est toujours activé et que vous voulez Tor en plus.

<!-- more -->

Si le VPN se déconnecte, Tor se déconnecte aussi. Les ponts snowflake utilisent UDP et ne peuvent pas se combiner avec ceci. obfs4, webtunnel et meek le peuvent.

## Tor installé sur cet ordinateur <!-- mod.tor -->

Utilise le Tor installé sur cet ordinateur au lieu de celui de l’application. Il cache la même chose. C’est pour ceux qui installent et entretiennent Tor eux-mêmes. Si ce n’est pas votre cas, laissez-le désactivé et choisissez « Par Tor » dans « Connexion ».

<!-- more -->

Il lance à part le Tor d’origine, écrit en C (`tor`). Un seul Tor fonctionne à la fois : activer celui-ci arrête celui de l’application (Arti) et le nœud redémarre.
