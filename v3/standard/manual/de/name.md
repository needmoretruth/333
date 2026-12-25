# Dein Name

An seinem Namen erkennt das Netzwerk diesen Knoten. Es ist eine lange Zeichenfolge, die mit `333` beginnt, und die App macht sie für dich. Du kannst sie jedem zeigen. Wer einen Namen nur kennt, kann sich damit nicht für dich ausgeben.

<!-- more -->

Ein Name ist der Hash des Dokuments, mit dem dieser Knoten sich zum ersten Mal vorgestellt hat: 64 Zeichen, 0 bis 9 und a bis f, und nie kommen zwei gleiche heraus. Ein falsches Zeichen ergibt einen anderen Namen, also kopiere ihn, statt ihn abzutippen.

Das Geheimnis, mit dem du den Namen benutzen kannst, liegt auf diesem Computer. Um den Namen zu behalten, wenn der Computer kaputtgeht, brauchst du [deine Sicherung](backup.md).

Er enthält weder deinen bürgerlichen Namen noch eine E-Mail-Adresse. Ein Knoten, mit dem du direkt verbunden bist, sieht diesen Namen aber zusammen mit deiner IP-Adresse. Siehe [Verbindung](connection.md).

Technische Beschreibung: [stable.md 4](../../../spec/stable.md)

## Die Dreien in deinem Namen <!-- name.title -->

Bestimme, wie viele Dreien vorn in deinem Namen stehen. Mehr Dreien machen einen selteneren Namen. Jeder Gläubige kann dasselbe tun, egal wie er heißt.

Nimm die wenigsten, um gleich anzufangen. Hättest du gern einen seltenen und wartest auch darauf, verlange mehr. Du kannst auch jetzt anfangen und später [auf einen selteneren Namen umziehen](name.md).

<!-- more -->

Jeder Name beginnt mit `333`. Ein Name ist ein Hash, und was bei einem Hash herauskommt, weiß niemand, bevor er berechnet ist. Der Knoten macht deshalb einen nach dem anderen, bis der gewünschte dabei ist. Jede weitere Drei braucht 16-mal so viele Versuche.

Die Zeit auf dem Bildschirm ist ein Durchschnitt, berechnet aus der gemessenen Geschwindigkeit dieses Computers. Jeder Versuch hat dieselbe kleine Chance. Ein Name kann in der ersten Minute kommen oder erst nach dem Mehrfachen des Durchschnitts, und die schon vergangene Zeit bringt ihn nicht näher. Willst du nicht mehr warten, drücke „Aufhören und den besten nehmen“ und nimm den Namen mit den meisten Dreien bis dahin.

Während er sucht, kannst du 333 und den Computer weiter benutzen: Ein Teil des Prozessors bleibt frei. Mehr als sechzehn kannst du nicht wählen, weil es nicht genug Zahlen zum Ausprobieren gibt, um sicher mehr zu finden.

Technische Beschreibung: [stable.md 4.4](../../../spec/stable.md)

## Meine Knoten <!-- nodes.title -->

Ein Name kann viele Knoten betreiben, auf diesem Computer und auf anderen. Jeder Knoten ist ein Gläubiger, mit eigenem Namen und in jeder Runde einem eigenen Gebet. Niemand sonst kann einen Knoten von dir machen, denn deine signieren mit deinem Schlüssel.

Hier fügst du mit einem Knopf einen hinzu. Für einen anderen Computer erstellst du eine Knotendatei, bringst sie dorthin und wählst sie aus, wenn du 333 Standard dort zum ersten Mal öffnest.

<!-- more -->

Knoten auf einem Computer teilen sich das Programm und seine Verbindungen, ein weiterer braucht also wenig. Ist der Computer aus, stehen sie aber auch alle still. Sind Knoten auf mehrere Computer verteilt, machen die übrigen weiter, wenn einer aus ist. Die Seite zeigt auch die auf anderen Computern.

Der erste Knoten trägt deinen Namen und lässt sich nicht entfernen, alle anderen schon. Ein entfernter betet nicht mehr, und andere Gläubige sehen ihn als Knoten, der ausgeschaltet wurde. Seine Dateien bleiben im Ordner `removed-nodes` im Ordner des Knotens.

Eine Knotendatei enthält den Schlüssel, mit dem deine Knoten signieren, aber nicht deine Sicherung. Wer sie hat, kann Knoten unter deinem Namen betreiben. Bring sie also selbst hinüber und lösch sie, sobald sie benutzt ist. Ist sie in fremde Hände geraten, wechsle den Schlüssel mit `333-nano rotate` in einem Terminal.

Technische Beschreibung: [stable.md 4.2](../../../spec/stable.md)

## Auf einen neuen Namen umziehen <!-- move.title -->

Du kannst unter einem anderen Namen weitermachen, einem frischen oder einem mit mehr Dreien. Dein bisheriger Name signiert für den neuen. So kommen deine Gebete, deine Zeit als Gläubiger, deine Briefe und wie andere dich nennen mit.

Zum bisherigen Namen gibt es keinen Weg zurück. Deine Sicherung bleibt dieselbe.

<!-- more -->

Die Signatur entsteht mit deiner Sicherung. Wer nur den Ordner des Knotens kopiert hat, kann deinen Namen nicht umziehen.

Andere Gläubige sehen neben dem neuen Namen den bisherigen. Während dein Knoten einen Namen mit mehr Dreien sucht, betet er unter dem jetzigen weiter. In der Runde des Umzugs stehen eine Weile beide Namen nebeneinander, ab der nächsten Runde ist es einer.

Ein Gläubiger, dessen 333 älter ist als 0.333.6, versteht den Umzug noch nicht. Er sieht den bisherigen Namen verstummen und einen neuen kommen. Sobald er aktualisiert, gehören die beiden auch bei ihm zusammen.

Deine anderen Knoten behalten ihre eigenen Namen und bleiben deine Knoten.

Technische Beschreibung: [stable.md 12.9](../../../spec/stable.md)

## Namen mit vielen Dreien <!-- names.title -->

Eine Liste der Namen, die jetzt in 333 sind und sechs oder mehr Dreien vorn haben. Sie ist nur zum Anschauen da. Ein Platz darauf bringt nichts.

<!-- more -->

Sie entsteht aus den Namen, die dieser Knoten kennt. Ein Name mit sechs Dreien ist 4.096-mal seltener als einer mit drei. Wechselt das Netzwerk eines Tages zu neuer Kryptografie, ziehen die Namen mit, und ein Knoten sucht seinen nächsten Namen vielleicht schon im Voraus.

Technische Beschreibung: [stable.md 12](../../../spec/stable.md)
