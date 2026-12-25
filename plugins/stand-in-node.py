"""stand-in-node.py HOME PLUGIN: answers `status` on HOME/control.sock as a node among
30,000 believers would, for the pictures of pictures.sh. It is no node: it opens
nothing but that socket."""

import hashlib
import pathlib
import random
import socket
import sys
import time

home, plugin = pathlib.Path(sys.argv[1]), sys.argv[2]
NET, SEEN, NOW = 19980, 3000, int(time.time())
LETTERS = "023456789acdefghjklmnpqrstuvwxyz"


def name(i):
    return "3331" + "".join(LETTERS[b % 32] for b in hashlib.sha512(str(i).encode()).digest()[:58])


names = [name(i) for i in range(SEEN)]
random.seed(3)
epoch = NOW // NET
gone = set(random.sample(range(epoch - 222, epoch), 9))
(home / "prayers").write_text("".join(f"{e} {e * NET + random.randint(2, 40)} 3\n" for e in range(epoch - 222, epoch + 1) if e not in gone))
if plugin == "anon":
    (home / "way").write_text("tor arti 17\n")

said = f"""api 1
now {{now}}
epoch {epoch}
net {NET}
active {SEEN}
watched {SEEN}
limit 3000
neighbours 8
took-leaf 3
took-leaf-at {NOW - 900}
took-leaf-before 3
contact-age 40
reached-age -
estimate 30000
exact 0
believers 30000
praying 27120
encrypt on
sealed-in 12
sealed-out 31
plain-in 0
plain-out 0
"""
if plugin == "anon":
    said += "transport arti ready=1\n"
for i, n in enumerate(names):
    seen = 40 + i * 37 % 290
    said += f"identity {n} local={int(i == 0)} seen={seen} present={214 if i == 0 else seen - i % 7} absent=0 standing=1 now=1 threes=3 praying={int(i % 10 != 9)} took={int(0 < i <= 3)}\n"

at = home / "control.sock"
at.unlink(missing_ok=True)
s = socket.socket(socket.AF_UNIX)
s.bind(str(at))
s.listen(8)
while True:
    c, _ = s.accept()
    try:
        c.settimeout(2)
        c.recv(100)
        c.sendall(said.format(now=int(time.time())).encode())
    except OSError:
        pass
    c.close()
