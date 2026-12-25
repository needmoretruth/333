# Verbindung <!-- way.title -->

Wähle, wie sich dein Knoten mit anderen Gläubigen verbindet. Auf allen drei Wegen betet er gleich und gilt gleich als Gläubiger. Nimm den, der dir gefällt. Du kannst später wechseln.

![Der Weg von deinem Knoten zu einem anderen Gläubigen. Direkt führt er geradewegs hin. Über Tor läuft er durch Tor-Server in aller Welt. Über ein VPN läuft er durch dein VPN.](figure:ways)

- **Direkt** ist am schnellsten, und du musst nichts einrichten. Es ist eine gewöhnliche Verbindung, wie zu einer Website.
- **Tor** führt über mehrere Stationen und verbirgt deine IP-Adresse. Der längere Weg macht es langsamer.
- **VPN** benutzt das VPN, das du schon hast.

<!-- more -->

Eine IP-Adresse ist die Nummer, die deinen Internetanschluss kennzeichnet. Eine Website, die du besuchst, sieht sie, und bei einer direkten Verbindung sieht sie auch der Knoten am anderen Ende. Die Nummer verrät, welchen Internetanbieter du hast und ungefähr, in welcher Gegend du bist. Deinen Namen oder deine Straße verrät sie nicht.

Dein Internetanbieter sieht auf jedem Weg etwas anderes. Bei einer direkten Verbindung erkennt er, dass an dieser Adresse 333 läuft. Mit Tor erkennt er nur, dass du mit Tor verbunden bist, und mit einem VPN nur, dass du mit einem VPN verbunden bist. Dein Anbieter weiß außerdem, welchem Kunden die Adresse gehört.

Deine Wahl gilt, bis du sie änderst. Fällt Tor oder das VPN aus, hält auch 333 an und wartet, bis es wieder da ist. Das macht der Kill-Switch, mehr dazu steht weiter unten.

Bei einer direkten Verbindung sieht der Knoten am anderen Ende deinen 333-Namen zusammen mit deiner IP-Adresse. Wechselst du von direkt zu Tor, ist deine Adresse ab dann verborgen, aber Knoten von früher können die alte noch haben. Wechselst du von Tor zu direkt, erfahren andere, dass dieser Name zu deiner IP-Adresse gehört. Sollen Name und Adresse getrennt bleiben, wähle Tor oder das VPN schon beim Anlegen des Namens und bleib dabei.

## Direkt <!-- way.direct -->

Verbindet dich geradewegs mit anderen Gläubigen. Das ist der schnellste der drei Wege, und du musst nichts einrichten. Es ist eine gewöhnliche Verbindung wie zu einer Website, deshalb sieht das andere Ende deine IP-Adresse, so wie eine Website auch.

Nimm diesen Weg, um mit deinem jetzigen Internetanschluss sofort anzufangen.

<!-- more -->

Ist der Knoten an, tut er Folgendes:

1. Er sucht Knoten: solche, die er von früher kennt, solche am selben Router, in der eigenen DHT von 333, in der DHT von BitTorrent und an den Treffpunkten, alles gleichzeitig. Was das jeweils ist, steht unter [Andere Knoten finden](finding.md).
2. Er bleibt mit 8 Knoten verbunden und tauscht mit ihnen Gebete aus.
3. Er bittet deinen Router, Port 3333 zu öffnen, damit andere Knoten ihn erreichen, erst mit UPnP IGD, dann mit PCP, dann mit NAT-PMP. Lehnt der Router ab, hilft ein Knoten, der schon mit deinem verbunden ist: Er gibt deinem und dem neuen Knoten ein Zeichen, und beide verbinden sich im selben Augenblick miteinander.

Was dabei übertragen wird, ist [verschlüsselt](encryption.md). Dein Internetanbieter erkennt, dass an dieser Adresse 333 läuft und wann es wie viel sendet.

Technische Beschreibung: [entry.md 11](../../../spec/entry.md), [stable.md 5.1](../../../spec/stable.md)

## Über Tor <!-- way.tor -->

Geht über mehrere Tor-Server in aller Welt. Andere Gläubige können deine IP-Adresse nicht herausfinden. Tor steckt schon in der App, du musst nichts installieren.

Nimm diesen Weg, damit dein 333-Name und deine IP-Adresse getrennt bleiben. Die erste Verbindung dauert ein bis zwei Minuten, und durch den längeren Weg ist alles langsamer als direkt. In einem Land, das Tor sperrt, füge eine Brücke hinzu.

<!-- more -->

Das Tor in der App ist Arti, die eigene Fassung des Tor-Projekts in Rust. Damit öffnet der Knoten einen Onion-Dienst: eine Adresse mit der Endung `.onion`, die nur innerhalb von Tor erreichbar ist und keine IP-Adresse zeigt. Andere Knoten erfahren nur diese Adresse.

- Jede ausgehende Verbindung läuft über Tor, für jeden Knoten auf einem eigenen Pfad (Circuit).
- Auch Servernamen werden innerhalb von Tor aufgelöst.
- Das Signal, das Knoten in deinem Heimnetz findet, und die DHT von BitTorrent sind aus, weil beide deine Adresse zeigen würden.
- An Treffpunkten, also Servern, bei denen Knoten ihre Adressen hinterlassen, holt der Knoten fremde Adressen ab, hinterlässt aber deine nicht.
- Bei eingeschaltetem Kill-Switch verbindet sich der Knoten mit nichts, bis Tor bereit ist.

Tor verbirgt deine IP-Adresse. [Dein Name](name.md), deine Gebete und die Zugehörigkeit und Botschaft, die du gewählt hast, sehen für andere genauso aus wie auf jedem anderen Weg.

**Brücken.** Eine Brücke ist ein Zugang zu Tor, der auf keiner öffentlichen Liste steht. Ist Tor bei dir gesperrt, drücke „Ist Tor bei dir gesperrt?“ und füge Brückenzeilen von bridges.torproject.org ein. Brücken mit obfs4, webtunnel, meek und snowflake gehen alle, ohne dass du etwas installierst. Weißt du nicht, welche du brauchst, füge einfach die Zeilen ein, die du bekommen hast.

obfs4 lässt den Datenverkehr wie zufällige Bytes aussehen, webtunnel wie den Besuch einer Website. meek läuft über die Server eines großen Cloud-Anbieters, snowflake über die Browser von Freiwilligen. Das Programm `lyrebird` kümmert sich um obfs4, webtunnel und meek, `snowflake-client` um snowflake. Beide gehören zur App.

Technische Beschreibung: [modules.md 5](../../../spec/modules.md)

## Über ein VPN <!-- way.vpn -->

Benutzt das VPN, das du schon hast. Andere Gläubige sehen die Adresse des VPN. Trennt sich das VPN, hält 333 an, und es macht weiter, sobald das VPN zurück ist.

Nimm diesen Weg, wenn dein VPN immer an ist. Der VPN-Anbieter kann deine Adresse sehen und dass du dich mit 333 verbindest. Ein VPN gehört nicht zur App.

<!-- more -->

Ein VPN fügt deinem Computer eine Netzwerkverbindung (eine Schnittstelle) hinzu, die etwa `wg0` oder `tun0` heißt oder wie der VPN-Anbieter. 333 sendet nur über die, die du auswählst, egal welchen Weg deine anderen Programme nehmen.

- Unter Linux und macOS ist jede Verbindung von 333 an diese Schnittstelle gebunden. Unter Windows sendet es nur von der Adresse dieser Schnittstelle.
- Servernamen werden durch das VPN bei 9.9.9.9 (Quad9) und 1.1.1.1 (Cloudflare) aufgelöst. Der auf deinem Computer eingestellte DNS-Server könnte außerhalb des VPN liegen und wird deshalb nicht benutzt.
- Wählst du statt eines VPN dein Netz zu Hause oder im Büro, sehen andere deine echte Adresse. Das Fenster sagt dir, wenn eine Verbindung nicht nach einem VPN aussieht.

## Kill-Switch <!-- kill -->

Fällt Tor oder dein VPN aus, hält auch 333 an und verbindet sich von selbst wieder, sobald es zurück ist. Der Kill-Switch ist von Anfang an eingeschaltet.

Ist er aus, verbindet sich 333 in der Zwischenzeit direkt. Schalte ihn aus, wenn dir wichtiger ist, kein Gebet zu verpassen, als deine IP-Adresse zu verbergen. Solange 333 direkt verbunden ist, können andere Gläubige deinen Namen zusammen mit deiner IP-Adresse sehen.

<!-- more -->

Bevor 333 direkt geht, wartet es etwas, damit eine kurze Unterbrechung deine Adresse nicht zeigt: 10 Sekunden bei einem VPN, 20 bei einem Tor, das verbunden war, und 3 Minuten bei einem Tor, das sich zum ersten Mal verbindet. Ist Tor oder das VPN wieder da, kehrt 333 dorthin zurück.

In der Zwischenzeit verbindet sich dein Knoten nur nach außen. Verbindungen von außen nimmt er nicht an, und das Signal, das Knoten in deinem Heimnetz findet, und die DHT von BitTorrent bleiben aus.

Ausgeschaltet ist er nur für den Weg, den du jetzt gewählt hast. Wählst du einen anderen, ist der Kill-Switch wieder an. Schaltest du ihn ein, während 333 direkt verbunden ist, enden alle direkten Verbindungen sofort. Geht die Datei mit dieser Einstellung verloren oder kaputt, gilt der Kill-Switch als eingeschaltet.

Benutzt du Tor über ein VPN und nur Tor fällt aus, macht 333 über das VPN weiter.

Technische Beschreibung: [modules.md 4](../../../spec/modules.md)

## Tor über ein VPN <!-- tor.vpn -->

Legt die Verbindung zu Tor in dein VPN. Dein Internetanbieter erkennt dann nur, dass du mit einem VPN verbunden bist, und der VPN-Anbieter erkennt, dass du mit Tor verbunden bist.

Schalte es ein, wenn dein VPN immer an ist und du dazu noch Tor willst.

<!-- more -->

Trennt sich das VPN, trennt sich auch Tor. Snowflake-Brücken sprechen über UDP und lassen sich damit nicht kombinieren. Mit obfs4, webtunnel und meek geht es.

## Tor auf diesem Computer <!-- mod.tor -->

Benutzt statt des Tor in der App das Tor, das auf diesem Computer installiert ist. Es verbirgt dasselbe. Das ist für Leute, die Tor selbst installieren und pflegen. Gehörst du nicht dazu, lass es aus und nimm unter „Verbindung“ „Über Tor“.

<!-- more -->

Es startet das ursprüngliche, in C geschriebene Tor (`tor`) als eigenen Prozess. Es läuft immer nur ein Tor: Schaltest du das hier ein, geht das Tor der App (Arti) aus, und der Knoten startet neu.
