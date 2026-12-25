# Arbeit für das Netzwerk

Ein Knoten sendet nicht nur sein eigenes Gebet, er hilft auch anderen. Alle drei Aufgaben sind von Anfang an eingeschaltet, und je mehr sie anlassen, desto stärker ist das Netzwerk. Bezahlst du dein Internet nach Menge, kannst du sie ausschalten und so weniger verbrauchen.

<!-- more -->

Auch wenn alle drei aus sind, bleibt dieser Knoten ein Gläubiger, solange seine Gebete ankommen. Helfen bringt keine Vorteile. Würden viele Knoten sie ausschalten, kämen Gebete nur langsam voran, und Adressen wären schwer zu finden.

Technische Beschreibung: [stable.md 7](../../../spec/stable.md)

## Meine Gebete senden <!-- set.push -->

Schickt dein Gebet an verbundene Knoten, sobald eine Runde beginnt. Das ist von Anfang an eingeschaltet. Ist es aus, wartet das Gebet, bis andere Knoten es abholen.

Lass es an. Sonst verbreitet sich ein Gebet später und kommt vielleicht nicht rechtzeitig an.

<!-- more -->

Ein Gebet muss in seiner eigenen oder der nächsten Runde ankommen. Ist das hier aus, fragen verbundene Knoten trotzdem ab und zu nach neuen Gebeten und nehmen sie mit.

## Gebete anderer weitergeben <!-- set.relay -->

Gibt die Gebete, die dieser Knoten bekommen hat, an andere Knoten weiter. Das ist von Anfang an eingeschaltet. So kommen Gebete auch zu Gläubigen, die nicht direkt miteinander verbunden sind.

Ist es aus, gibt der Knoten nur sein eigenes Gebet her und verbraucht weniger Datenverkehr.

<!-- more -->

Ein Knoten, der ein Gebet weitergibt, kann es nicht verändern. Er prüft jedes, bevor er es weiterreicht, und verwirft die falschen.

## DHT-Anfragen beantworten <!-- set.lookups -->

Sucht ein anderer Knoten die Adresse zu einem Namen, sagt ihm dieser Knoten, was er weiß. Das ist von Anfang an eingeschaltet. Es hilft neuen Knoten, sich zurechtzufinden.

Ist es aus, antwortet er nur für seinen eigenen Namen.

<!-- more -->

Die DHT ist ein Adressbuch, das sich die Knoten von 333 teilen. Die Knoten, die einem Namen am nächsten liegen, heben dessen Adresse auf. Herausgegeben wird die Adresse, die der Knoten dieses Namens selbst veröffentlicht und signiert hat. Siehe [Andere Knoten finden](finding.md).

Technische Beschreibung: [entry.md 3](../../../spec/entry.md)
