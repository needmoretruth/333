# Treffpunkt betreiben <!-- mod.meet -->

Eröffnet auf diesem Computer einen Server, der neuen Knoten hilft, andere zu finden. Knoten kommen vorbei, hinterlassen ihre Adresse und nehmen die der anderen mit.

Das passt für jemanden, der einen Server hat, der immer an ist, und der will, dass 333 weniger von einem einzigen abhängt. Um ein Gläubiger zu sein, brauchst du es nicht. Die Adresse des Servers ist öffentlich, und er erfährt die Adresse jedes Knotens, der vorbeikommt.

<!-- more -->

## Einen eröffnen

Du brauchst eine feste IP-Adresse und einen Port, der von außen erreichbar ist. Ein gemieteter Server passt besser als ein Computer hinter einem Router zu Hause. Die Adresse stellst du im Expertenmodus unter „Alle Befehle“ ein: Drücke neben diesem Modul „Verwalten“. Auf einem Server, auf dem nur 333-nano läuft, geht es so.

`333-nano module set meet listen IP:PORT`

Gib die Adresse dann anderen Gläubigen. Sie tragen sie im Expertenmodus unter „Treffpunkte“ ein.

## Was er kann und was nicht

- Adresseinträge sind von den Knoten signiert, die sie hinterlassen. Der Server kann also keinen erfinden oder ändern.
- Er kann einige verschweigen oder auswählen, welche er herausgibt. Deshalb suchen Knoten einander auf mehreren Wegen.
- Gebete laufen nicht über ihn. Fällt er aus, bleiben Knoten verbunden, die es schon sind.

Der offizielle ist `meet.the333.dev:3330`. Wie Knoten ihn benutzen, steht unter [Andere Knoten finden](finding.md).

Technische Beschreibung: [entry.md 4](../../../spec/entry.md)
