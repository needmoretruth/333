# Encryption

Keeps others from reading what nodes send each other. A prayer is public and no secret. What encryption covers is which nodes this computer deals with and what passes between them.

<!-- more -->

Encryption does not hide your IP address. For that, choose Tor or a VPN under [Connection](connection.md).

## Encrypt connections <!-- set.encrypt -->

Encrypts what goes between this node and others. It is on from the start. Off, your internet provider or someone on the same Wi-Fi can read it.

There is hardly ever a reason to turn it off. People do so to inspect the traffic while testing.

<!-- more -->

When a connection starts, its keys are agreed in two ways and both are used.

- X25519, the key exchange in wide use today, inside the Noise protocol as `Noise_NX_25519_ChaChaPoly_SHA256`.
- ML-KEM-768, built to withstand quantum computers.

If one is broken the other still keeps the contents unread. Someone watching the line can tell that this address runs a 333 node, and when and how much it sends.

If the other node has encryption off, that connection is made without it. To refuse those, turn on the setting below.

Technical specification: [stable.md 5.1](../../../spec/stable.md)

## Only nodes that encrypt <!-- set.only -->

Does not connect to nodes with encryption off. Turn it on if nothing this node sends should ever travel unencrypted.

There are a few fewer nodes to connect to. Their prayers reach you through others, so the number of believers stays the same.

<!-- more -->

It needs "Encrypt connections" to be on. Someone on the line who pretends that the other side cannot encrypt gets no connection either.
