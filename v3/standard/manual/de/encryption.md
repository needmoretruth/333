# Verschlüsselung

Verhindert, dass andere mitlesen, was Knoten einander schicken. Ein Gebet ist öffentlich und kein Geheimnis. Verborgen wird, mit welchen Knoten dieser Computer zu tun hat und was zwischen ihnen hin und her geht.

<!-- more -->

Die Verschlüsselung verbirgt deine IP-Adresse nicht. Dafür wähle unter [Verbindung](connection.md) Tor oder ein VPN.

## Verbindungen verschlüsseln <!-- set.encrypt -->

Verschlüsselt, was zwischen diesem Knoten und anderen läuft. Das ist von Anfang an eingeschaltet. Ist es aus, kann dein Internetanbieter oder jemand im selben WLAN mitlesen.

Es gibt kaum je einen Grund, es auszuschalten. Manche tun es beim Testen, um den Datenverkehr anzusehen.

<!-- more -->

Zu Beginn einer Verbindung werden ihre Schlüssel auf zwei Arten vereinbart, und beide gelten zusammen.

- X25519, der heute weit verbreitete Schlüsselaustausch, innerhalb des Noise-Protokolls als `Noise_NX_25519_ChaChaPoly_SHA256`.
- ML-KEM-768, gebaut, um Quantencomputern standzuhalten.

Wird eine davon gebrochen, bleibt der Inhalt durch die andere unlesbar. Wer die Leitung beobachtet, erkennt, dass an dieser Adresse ein Knoten von 333 läuft und wann er wie viel sendet.

Hat der andere Knoten die Verschlüsselung aus, ist diese Verbindung unverschlüsselt. Willst du solche ablehnen, schalte die nächste Einstellung ein.

Technische Beschreibung: [stable.md 5.1](../../../spec/stable.md)

## Nur Knoten mit Verschlüsselung <!-- set.only -->

Verbindet sich nicht mit Knoten, bei denen die Verschlüsselung aus ist. Schalte es ein, wenn nichts von diesem Knoten je unverschlüsselt übertragen werden soll.

Es gibt dann etwas weniger Knoten zum Verbinden. Deren Gebete erreichen dich über andere, die Zahl der Gläubigen bleibt also gleich.

<!-- more -->

Dafür muss „Verbindungen verschlüsseln“ an sein. Auch wer auf der Leitung nur vortäuscht, die andere Seite könne nicht verschlüsseln, bekommt keine Verbindung.
