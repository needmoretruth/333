# Briefe <!-- mod.mail -->

Schreib jedem Gläubigen, dessen 333-Namen du kennst, und lies seine Antwort. Ist sein Computer aus, heben die Computer anderer Gläubiger deinen Brief verschlossen auf und übergeben ihn, sobald er wieder an ist.

Auch die andere Person muss Briefe eingeschaltet haben. Hat sie das noch nicht, wartet, was du schreibst, und geht ab, sobald sie es tut. Dein Computer muss dann an sein.

Solange Briefe an sind, hebt auch dein Computer verschlossene Briefe anderer auf. Dafür verleiht er bis zu 256 MB. Ändern kannst du das in den Einstellungen der Briefe.

<!-- more -->

## Wie weit ein Brief ist

| | |
|---|---|
| Wird gesendet | Es wird ein anderer Computer gesucht, der ihn nimmt. Lass 333 an. |
| Unterwegs | Ein anderer Computer hat ihn. Du kannst deinen jetzt ausschalten. |
| Angekommen | Der Computer der anderen Person hat ihn geöffnet. Ob sie ihn gelesen hat, steht hier nicht. |
| Wartet | Die Person hat Briefe nicht eingeschaltet, oder du weißt es noch nicht. |

Ein Computer hebt einen Brief 30 Tage lang auf. Ist er bis dahin nicht angekommen, schickt dein Knoten ihn noch einmal, wann immer er an ist, und hört nach 180 Tagen auf. Hat die andere Person „Ankunft melden“ ausgeschaltet, bleibt ein Brief unterwegs, auch wenn er schon da ist.

Auch Dateien gehen als Brief, jede bis etwa 15 MB.

## Leute, die du nicht kennst

Briefe von einem Namen, dem du nie geschrieben und den du nie angenommen hast, liegen getrennt. Nimm ihn an oder antworte, dann kommen die nächsten in deine Liste. Blockierst du einen Namen, verschwinden seine Briefe und Beiträge von hier. Er erfährt davon nichts.

Das Zeichen neben einem Namen sagt, ob er ein Gläubiger ist, nach den Gebeten, die dein eigener Knoten gesehen hat. Auch Namen, die keine Gläubigen sind, können schreiben. Willst du nur Gläubige sehen, stell das in den Einstellungen der Briefe ein.

## An alle schreiben

Einen Beitrag kann jeder lesen, der Briefe eingeschaltet hat, und daneben steht der 333-Name, der ihn geschrieben hat. Computer kopieren Beiträge voneinander, deshalb lässt sich einer nach dem Senden nicht zurücknehmen. Nach 30 Tagen wird er nicht mehr weitergegeben.

## Wer was sehen kann

- **Was in einem Brief steht.** Öffnen können ihn nur der Computer, der ihn geschrieben hat, und der, für den er ist.
- **Computer, die einen Brief aufheben.** Sie sehen seine Größe, seinen Tag und wann er zu ihnen kam. Sie sehen nicht, von wem er ist und für wen.
- **Der erste Computer, dem du ihn übergibst.** Er sieht die IP-Adresse des Computers, der ihn übergeben hat. Ob du ihn geschrieben oder nur weitergegeben hast, erkennt er nicht. Mit Tor sieht er auch die Adresse nicht.
- **Dein Internetanbieter.** Er kann sehen, dass etwas in der Größe eines Briefs hinausging, das vorher nicht hereinkam. Tor verbirgt, wohin es geht, aber nicht, dass etwas gesendet wurde.
- **Dass du Briefe benutzt.** Das ist öffentlich. Jeder kann sehen, dass dein Name sie eingeschaltet hat.
- **Wer diesen Computer an sich nimmt.** Er kann die Briefe lesen, die du bekommen und geschickt hast. Gelöschte Briefe sind weg.

**Solange es nur wenige Gläubige gibt**, ist Raten leichter. Bei vieren kommt ein Brief von einem unter höchstens dreien. Wer weiß, wann Briefe unterwegs waren und wann jemand am Computer saß, kann erraten, wer wem geantwortet hat. Was geschrieben wurde, bleibt trotzdem verschlossen. Je mehr Gläubige es gibt, desto schwerer wird das Raten.

## Wie er verschlossen wird

Jeder Brief ist mit ML-KEM-1024 und X25519 zusammen verschlossen, und um ihn zu öffnen, müsste man beide brechen. Der Knoten des Empfängers macht jeden Tag einen neuen Schlüssel und vernichtet den alten nach 30 Tagen. Wird der Computer danach gestohlen, bleiben verschlossene Briefe zu, die jemand früher kopiert hat.

Technische Beschreibung: [messages.md 4](../../../spec/messages.md), [messages.md 6](../../../spec/messages.md), [messages.md 11](../../../spec/messages.md)
