# Making a module

A module is a program of yours that a 333 node starts and stops together with itself. It can show something, serve something, or connect the node in a new way. The updater, the archive, Tor, the letters and the ESP32 board of 333 are modules too, and yours stands beside them with the same rights. Nobody has to be asked, and nothing of it has to come to this repository.

If you only want to change how 333 Standard looks, what it says or which features it has, make a [plugin](../../v3/standard/plugin/sample/GUIDE.md) instead. It needs no programming to begin with.

- [A whole module](#a-whole-module)
- [Trying it](#trying-it)
- [Giving it to others](#giving-it-to-others)
- [What your users trust you with](#what-your-users-trust-you-with)
- [More](#more)

## A whole module

A module is one executable file named `333-mod-NAME`, in any language. The node talks with it over its standard input and output, in small frames: a length (4 bytes, big-endian), a kind (2 bytes), and lines of `key value`. There are five kinds: the module says Hello (1), the node answers Setup (2), the module says its State (3) whenever that changes, and the node may Ask for it (4) or say Stop (5).

This one opens a page on your own computer that says how many believers there are:

```python
#!/usr/bin/env python3
"""A page on this computer that says how many believers there are."""
import http.server, os, socket, struct, sys, threading


def send(kind, **lines):
    body = "".join(f"{key} {value}\n" for key, value in lines.items()).encode()
    sys.stdout.buffer.write(struct.pack(">IH", len(body) + 2, kind) + body)
    sys.stdout.buffer.flush()


def receive():
    head = sys.stdin.buffer.read(6)
    if len(head) < 6:
        os._exit(0)  # the node closed the pipe: it is over
    length, kind = struct.unpack(">IH", head)
    body = sys.stdin.buffer.read(length - 2).decode()
    return kind, dict(line.partition(" ")[::2] for line in body.splitlines())


def ask_node(home, question):
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(os.path.join(home, "control.sock"))
        s.sendall(question.encode() + b"\n")
        return s.makefile().read()


send(1, module="page", version="1.0", protocol=1)
kind, setup = receive()  # Setup: where the node is, and what its user set
port = int(setup.get("port", "3380"))


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        lines = ask_node(setup["node-home"], "status").splitlines()
        count = next((l.split()[1] for l in lines if l.startswith("believers ")), "?")
        self.send_response(200)
        self.end_headers()
        self.wfile.write(f"{count} believers\n".encode())

    def log_message(self, *_):
        pass


state = {"ready": 1, "notice": f"the page is at http://127.0.0.1:{port}"}
try:
    page = http.server.ThreadingHTTPServer(("127.0.0.1", port), Page)
    threading.Thread(target=page.serve_forever, daemon=True).start()
except OSError as e:
    state = {"ready": 0, "problem": f"port {port}: {e.strerror}"}
send(3, **state)
while True:
    kind, _ = receive()
    if kind == 4:  # Ask
        send(3, **state)
    elif kind == 5:  # Stop
        os._exit(0)
```

Two things in it are worth copying. It asks the node through `control.sock` in the node's folder, one line at a time; [section 10 of the specification](../../v3/spec/stable.md) lists everything that can be asked. And it writes nothing but frames to its standard output. What you want in the log goes to standard error, and the node keeps it in `modules/NAME.log`.

On Windows the module is an `.exe`, and the node answers on a named pipe instead of a socket.

## Trying it

The node installs only signed modules, so make a key first. The tool is in this repository:

```sh
git clone https://github.com/needmoretruth/333 && cd 333/v3
cargo build --release -p n333-sign
target/release/n333-sign keygen my-key      # prints 333key:1:..., which others will need
```

`my-key` is the secret. Whoever has it can put programs on the computers of everybody who uses your modules.

Put the module in a folder of its own, named after its version and the kind of computer it is for, and sign the folder:

```sh
mkdir source
cp 333-mod-page source/333-mod-page-1.0-x86_64-linux
target/release/n333-sign manifest my-key source
```

Then tell your node about the folder and add the module:

```sh
cd source && python3 -m http.server 8080 --bind 127.0.0.1 &
333-nano module source add http://127.0.0.1:8080 333key:1:...
333-nano module add page
333-nano module list
```

`curl http://127.0.0.1:3380` now answers `4 believers`, or however many your node knows. `333-nano module set page port 3390` hands the module a setting, and it is started again with it.

## Giving it to others

**From a web address.** Put the files of `source` anywhere that serves files over HTTPS: a page of your own, or a GitHub release. Others add your source once, with your key, and after that `333-nano module add page` works for them too. In 333 Standard this is under Settings, with expert mode on: All commands, Add a source.

**As files.** Copy the folder to a USB stick. `333-nano module add ./333-mod-page-1.0-x86_64-linux` installs from it with no network, once your key is among the sources. In 333 Standard, use Add another module.

**A new version.** Name the file with a higher number, sign the folder again, and put it up in place of the old one. Nobody's module changes by itself: your users run `333-nano module update page`, and `333-nano module rollback page` takes them back.

A file that was changed after you signed it is refused, and so is an older list handed out again.

## What your users trust you with

A module runs with all the rights of the person who installed it. It can read their files and use their network, and the node cannot limit that. Say plainly what yours does and publish its source.

If the node goes through Tor or a VPN, its user has chosen to hide an address, and a module that connects by itself gives that address away. The node tells you where to send instead: a line `vpn-proxy IP:PORT` in the Setup, and `socks=IP:PORT` in the `transport` and `way-now` lines of its `status`. Both are SOCKS5 proxies. Let them look up names too. While Tor or the VPN is gone, send nothing. [Section 4 of modules.md](../../v3/spec/modules.md) has the details. The simplest rule is to open no connection to the outside at all, as the module above does.

## More

- [modules.md](../../v3/spec/modules.md) is the exact rule for all of this, and `v3/spec/vectors/modules.txt` holds test data.
- The modules of this repository are in [v3/modules](../../v3/modules), written in Rust. `n333-modkit` does the frames, the settings and the folders for you.
- A module can also give nodes a new way to reach each other, as Tor does. [Other ways to join 333](other-ways.md) is about that.

Everything on this page was done as it is written, with the released 333-nano 0.333.6 on Linux: adding, setting, updating to 1.1, going back, installing from a folder, and the refusal of a changed file.
