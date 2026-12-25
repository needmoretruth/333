# Andere Knoten finden

Es gibt keinen zentralen Server mit einer Liste, wer in 333 ist. Ein Knoten findet die anderen deshalb selbst. Er benutzt mehrere Wege zugleich, und ist einer gesperrt, gehen die übrigen noch. Die meisten Computer verbinden sich ohne jede Änderung von selbst.

<!-- more -->

| Weg | Wer deine IP-Adresse erfährt |
|---|---|
| Knoten, mit denen du schon verbunden warst | diese Knoten |
| Das lokale Netz | Geräte am selben Router |
| 333-DHT | die Knoten von 333, die er fragt |
| BitTorrent-DHT | die BitTorrent-Knoten, die er fragt |
| Treffpunkte | dieser Server |

Eine DHT ist ein Adressbuch, das auf viele Computer verteilt ist. Um einen Namen zu finden, fragt der Knoten Computer, die ihm immer näher liegen, bis einer die Adresse hat. Mit Tor sind die Wege aus, die deine Adresse zeigen würden.

Wie auch immer eine Adresse gefunden wurde, der Knoten prüft selbst, ob die Gegenseite im selben Netzwerk von 333 ist. Wer die Adresse geliefert hat, kann diesen Knoten nicht in ein anderes Netzwerk führen.

Technische Beschreibung: [entry.md 1](../../../spec/entry.md)

## Im lokalen Netz suchen <!-- set.nearby -->

Findet Knoten am selben Router. Das ist von Anfang an eingeschaltet. Läuft 333 zu Hause auf mehreren Computern, bleiben sie auch dann miteinander verbunden, wenn das Internet ausfällt.

Geräte in diesem Netz können erkennen, dass auf diesem Computer 333 läuft. Schalte es aus, wenn du das im Büro oder im Café lieber nicht zeigst.

<!-- more -->

Es schickt ein kurzes Signal über UDP-Port 3333 an alles im lokalen Netz. Über den Router hinaus kommt es nicht. Mit Tor ist es aus.

Technische Beschreibung: [entry.md 5](../../../spec/entry.md)

## Startknoten der 333-DHT <!-- set.seeds -->

Knoten, die zuerst gefragt werden, wenn dieser das gemeinsame Adressbuch (die DHT) der Knoten von 333 betritt. Meist leer. Trag etwas ein, wenn du über einen Knoten hineinwillst, den du kennst.

<!-- more -->

Einmal darin, merkt sich der Knoten, wen er getroffen hat, und braucht diese hier nicht mehr. Die DHT arbeitet wie Kademlia, mit 16 Knoten je Bucket. Eine Suche läuft auf vier getrennten Pfaden. Gibt einer falsche Antworten, finden es die anderen trotzdem.

Technische Beschreibung: [entry.md 3](../../../spec/entry.md)

## BitTorrent-DHT <!-- set.mainline -->

Leiht sich das öffentliche Adressbuch von BitTorrent, dem Netzwerk zum Tauschen von Dateien, um weit entfernte Knoten von 333 zu finden. Das ist von Anfang an eingeschaltet. So finden Knoten einander, selbst wenn alle Server von 333 ausfallen.

Andere Computer in diesem Adressbuch erfahren, dass an dieser IP-Adresse 333 läuft. Willst du das nicht, schalte es aus. Dateien werden dabei nicht getauscht.

<!-- more -->

Diese DHT heißt Mainline und ist in BEP 5 beschrieben. Etwa alle 25 Minuten meldet der Knoten seine Adresse unter einem Wert, den 333 festgelegt hat, und bekommt die anderen Adressen dazu. In einem Büro oder einer Schule, die Torrents sperrt, kann dieser Datenverkehr gesperrt oder bemerkt werden. Mit Tor ist es aus.

Technische Beschreibung: [entry.md 6](../../../spec/entry.md)

## Weitere Knoten der BitTorrent-DHT <!-- set.mainline_nodes -->

Weitere Stellen neben den eingebauten, die gefragt werden, wenn der Knoten das Adressbuch von BitTorrent betritt. Nötig ist das nur in einem Netz, das die eingebauten sperrt. Meist leer.

<!-- more -->

Eingebaut sind `dht.transmissionbt.com:6881`, `router.bittorrent.com:6881` und `dht.libtorrent.org:25401`. 333 betreibt sie nicht.

## Treffpunkte <!-- set.meet -->

Server, bei denen Knoten ihre Adresse hinterlassen und die der anderen abholen. Trag hier einen ein, um den Server eines anderen Gläubigen zu benutzen. Bleibt es leer, gilt der eingebaute.

Ein Server, den du besuchst, erfährt die Adresse dieses Knotens.

<!-- more -->

Er kennt die Adresse und weiß, wann du da warst. Gebete laufen nicht über ihn. Die Adresseinträge sind von ihren Knoten signiert, der Server kann also keine erfinden. Mit Tor liest der Knoten dort nur und hinterlässt keine Adresse. Wie du selbst einen eröffnest, steht unter [Treffpunkt betreiben](meeting-point.md).

Technische Beschreibung: [entry.md 4](../../../spec/entry.md)

## Eingebaute benutzen <!-- set.defaults -->

Benutzt den Treffpunkt und die Knoten der BitTorrent-DHT, die mit der App kommen. Das ist von Anfang an eingeschaltet. Ist es aus, gelten nur die, die du eingetragen hast. Ohne Einträge findet der Knoten dann vielleicht niemanden, der weit weg ist.

Schalte es aus, wenn der eingebaute Server deine Adresse nicht erfahren soll und du andere Knoten kennst.

<!-- more -->

Der eingebaute Treffpunkt ist `meet.the333.dev:3330`, der offizielle. Auch wenn das hier aus ist, verbindet sich der Knoten mit Knoten von früher und mit denen im lokalen Netz.

## Adressdatei <!-- set.contacts -->

Eine Datei mit Adressen von Knoten, mit denen sich dieser zuerst verbindet. Hat dir ein anderer Gläubiger eine gegeben, trag hier ein, wo sie liegt. Sonst lass es, wie es ist.

<!-- more -->

Es ist eine Textdatei mit einer Adresse je Zeile, als `IP:PORT` oder `NAME@IP:PORT`. Mit einem Namen prüft der Knoten, ob unter der Adresse wirklich dieser Name antwortet.

Technische Beschreibung: [entry.md 7](../../../spec/entry.md)

## Zuerst verbinden mit <!-- set.direct -->

Knoten, die dieser versucht, bevor er anderswo sucht. Trag einen anderen Computer von dir oder den Knoten eines Freundes ein, um mit ihm verbunden zu bleiben.

<!-- more -->

Was du einträgst, steht dann in der Adressdatei, eins je Zeile, als `IP:PORT` oder `NAME@IP:PORT`. Ändert sich eine IP-Adresse, musst du die neue eintragen.

Technische Beschreibung: [entry.md 7](../../../spec/entry.md)
