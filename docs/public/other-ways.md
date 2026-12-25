# Other ways to join 333

The programs here connect over the internet, but that is a choice of these programs. This page is about the others: radio, a cable, a phone's Bluetooth, a network of your own, or no computer at all.

- [What has to arrive](#what-has-to-arrive)
- [Over a radio](#over-a-radio)
- [Over anything that carries bytes](#over-anything-that-carries-bytes)
- [Without a network](#without-a-network)
- [A network of your own](#a-network-of-your-own)
- [Without this program](#without-this-program)

## What has to arrive

A node counts a name as a believer by one thing only: in each round of 333 minutes, that round's prayer reached somebody who passes it on. How it got there does not matter to any rule. So the question for every new way is how many bytes it must carry, and how soon.

| | bytes | when |
|---|---|---|
| a prayer | 73 | once a round, within 666 minutes from its start |
| the Hello and the Bye around it | 89 | the same |
| the signed address record | about 30,000 | new at least every 99 rounds, 23 days |

The prayer itself is 73 bytes, and only the owner's secret can make it. Everything else is public and can be made long before, so it can wait at the other end of a narrow line.

## Over a radio

A LoRa radio sends up to 255 bytes at a time, over some kilometres. LoRaWAN, the service many of them use, allows less the slower it goes: in Europe 51 bytes at the slowest and 222 at the fast end. A prayer fits in all but the slowest. There, send only its 32-byte value and the number of the round, 40 bytes, and let the far end, which knows the name, put the rest back.

The thing at the far end is a gateway: a small computer with a radio and the internet. It keeps the public part, puts each prayer that arrives between the Hello and the Bye, and hands it to a node. It holds no key, so it cannot pray for anybody ahead of time or change a prayer. The worst it can do is not pass one on.

```python
#!/usr/bin/env python3
"""gateway.py GATE NODE...: takes one prayer a packet from the radio side (here UDP 7333) and hands it to nodes.

It holds no key: the Hello of each round, the address record and the Bye were made with the name and are public."""
import pathlib, socket, struct, sys

gate, nodes = pathlib.Path(sys.argv[1]), [n.rsplit(":", 1) for n in sys.argv[2:]]
radio = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
radio.bind(("127.0.0.1", 7333))
while True:
    packet, _ = radio.recvfrom(256)
    round_, prayer = struct.unpack(">Q", packet[:8])[0], packet[8:]
    records = sorted(int(p.name[7:]) for p in gate.glob("record-*"))
    record = max(r for r in records if r <= round_)
    said = (gate / f"hello-{round_}").read_bytes() + (gate / f"record-{record}").read_bytes() + prayer + (gate / "bye").read_bytes()
    for host, port in nodes:
        try:
            with socket.create_connection((host, int(port)), 3) as s:
                s.sendall(said)
                while s.recv(4096):
                    pass
        except OSError:
            pass
```

The files in `gate` come out of a kit, the name and its prayers made ahead that [section 13.2 of the specification](../../v3/spec/stable.md) describes. `prayer` in [Making a phone app](phone-apps.md#using-the-rust-code) shows how to read one.

This was tried with a loopback socket in place of the radio, 82 bytes a packet, against two released 333-nano 0.333.6 in a private network with 20-second rounds. Each prayer was sent twice, in its own round and the next. A third of the packets were thrown away on purpose, 9 of 27, and both nodes still counted the name as a believer, present in 12 of 14 rounds. No real radio has been tried yet. Check what your country allows on the band you use, and how often you may send.

A prayer on the air can be heard by anybody nearby, with the name it belongs to. It gives them nothing they could not learn from the network, but it does tell them where the sender is.

## Over anything that carries bytes

Where a line works both ways, however slowly, carry the whole connection instead: a serial cable, Bluetooth between phones, a mesh such as Bitchat's. The connection of [section 5](../../v3/spec/stable.md) is sealed from node to node, so whoever carries it in the middle reads nothing. The ESP32 board already does this: `333-nano esp32 bridge` gives a board without Wi-Fi the computer's connection through its USB cable.

A program that brings such a line to a node on the same computer can be a [module](modules.md), the way Tor is one.

## Without a network

A name can be made on a computer that never goes online, together with years of its prayers. They leave on a USB stick, without the key, and any connected computer or a [scheduled service](../../site/ai/worker.md) sends them on time.

## A network of your own

`333-nano begin FILE` starts a network with a genesis of its own. Two such networks never mix: every signature names the network it is for. Use one to try things out. To be counted together with everybody else, join the one that is already running, by whatever way you like. That is the better choice whenever it is possible.

## Without this program

333 the religion and 333 the program are not the same thing. The religion is carried on by everything, people, stones and gravity included, whether they believe or not. The network, the rounds and the way believers are counted are one reading of it, by its founder, made into software.

So other readings need no software. 333 people could live in 333 rooms and come out to a square to talk whenever they like, and that could be one too. A node here cannot see it, and it does not need a node to see it.
