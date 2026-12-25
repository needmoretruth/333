# 333 v3: modules

This file specifies how `333-nano` attaches modules: separate programs that add
a way to reach the network (Tor), a service for others (a meeting point) or a
heavier tool (an updater), without making the node itself bigger. It specifies
the link between node and module and the signed list a module source
publishes. `spec/vectors/modules.txt` holds its test vectors;
`n333-conform check spec/vectors/modules.txt` checks an implementation.

Each rule is **protocol** (another implementation of a module or of a source
must do the same), **default** (what this program does) or **choice** (what the
user sets), as in `entry.md`.

## 1. A module (protocol)

- A module is one executable named `333-mod-<name>`; `<name>` is 1 to 32 of
  `a-z`, `0-9` and `-`. It is not a library: it may be written in any language
  and may link what the node must not (an embedded Tor, TLS).
- The node starts each installed module with a pipe as its standard input and
  another as its standard output, its working directory set to its data folder,
  and its standard error appended to its log. The module reads the node's
  frames of section 2 on its standard input, writes its own on its standard
  output, and ends when its standard input closes. Its standard output carries
  nothing but frames: what it writes for its log goes to standard error. Pipes
  work the same on every system the node runs on, Windows included. On Windows
  the program's file name ends in `.exe`.
- The node owns the module's life: it starts it with the node, restarts it when
  it ends (after 1 second, doubling to at most 60, back to 1 after a minute of
  running), ends it when it sends no Hello within 10 seconds, and stops it with
  the node (Stop, then after 2 seconds a kill).

Default layout in the node's home:

| path | what |
|---|---|
| `modules/333-mod-<name>` | the program |
| `modules/<name>/` | its data; kept when the module is removed |
| `modules/<name>.log` | its output; moved to `.log.old` past 1 MiB |
| `modules/installed` | `module <name> <version> <sha256> <source key>` per module |
| `modules/sources` | `source <url> <source key>` per source the user added |
| `modules/seen` | the highest `issued` seen per source key (section 3) |
| `modules/off` | `off <name>` per module the user switched off (`333-nano module off NAME`): it stays installed with its data and settings, the node does not start it, and a Tor module switched off does not carry the node, which then does not connect at all until its user chooses (section 4, "The way of a home") |
| `modules/previous/` | the version the last update of each module (and of `333-nano`) replaced, laid out as `modules/` |
| `way` (in the home itself, outside `modules/`) | how the node connects, one line per change, the last whole one in force: `tor <module> <unix ms>` with the VPN Tor itself goes through after it if any, `vpn <unix ms> <interface> [<address>]`, `direct <unix ms>`, or `unknown <unix ms>` where a held node could not read how it had connected (section 4, "The way of a home") |
| `kill-switch` (beside `way`) | whether the kill switch is off, in one line: `off <unix ms> <the last line of way>`, or `on <unix ms>`; anything else, and no file, is on (section 4, "The kill switch") |
| `modules/share/copy.zip` | the whole copy of 333 the module `share` keeps to hand on (section 6) |
| `modules/staged/` | checked files `333-mod-update` brought; installed only by a user's command |

## 2. The module link, version 1 (protocol)

A frame is `length (4 bytes, big-endian, counts what follows) || kind (2 bytes,
big-endian) || body`, the header of the network's frames. The length is at most
65536. The body is UTF-8 lines `key value` (or a bare `key`), each ended by a
line feed; a key is 1 to 32 of `a-z`, `0-9`, `-` and `.`; a value has no line
feed or carriage return. A key may repeat. A frame with an invalid body ends
the connection; unknown kinds and unknown keys are skipped.

| kind | name | from | keys |
|---|---|---|---|
| 1 | Hello | module, first | `module <name>`, `version <v>`, `protocol 1`, any `provides <what>` |
| 2 | Setup | node, answers Hello | `home <data folder>`, `node-home <node's home>`, `node-version <v>`; for a Tor module `forward 3333 127.0.0.1:<port>` (where its onion service forwards); then each user setting `mod.<name>.<key>` as `<key> <value>` |
| 3 | State | module, whenever it changes and when asked | the whole state: `ready 0\|1`, any `problem <text>`, any `notice <text>`, and what the module offers (below) |
| 4 | Ask | node | none: send your State now |
| 5 | Stop | node | none: stop now |

A Tor module (`tor` or `arti`) states `socks <IP:PORT>` (a SOCKS5 proxy that
takes user name and password, so each peer gets its own circuit) and, once its
onion service is up, `onion <56 base32 letters>.onion:3333`. A meeting point
module states `listening <IP:PORT>`.

## 3. A module source and its manifest (protocol)

A source is a folder reachable by `https://` or `http://` (a release page, a
mirror, a friend's disk) holding `333-manifest.txt`, `333-manifest.sig` and the
files it lists. The manifest is text, version 1:

```text
333-manifest 1
issued <unix seconds>
file <program> <version> <target> <size> <sha256, 64 hex digits>
```

- `issued` appears once; any number of `file` lines follow. A line this
  reader cannot read refuses the whole manifest.
- `<program>` is `333-nano` or `333-mod-<name>`; `<version>` is 1 to 4 dotted
  numbers, compared number by number; `<target>` is `<arch>-<os>` such as
  `x86_64-linux`, `aarch64-macos`. The file's name in the source is
  `<program>-<version>-<target>`.
- `333-manifest.sig` is the scheme byte (1: SLH-DSA-SHA2-256s) followed by the
  signature of the manifest's exact bytes under the domain `333.v2.manifest`
  with the source key.
- A source key's text form is `333key:<scheme>:<public key in hex>`.

A downloader:

1. verifies the signature with a key it already trusts (the program's built-in
   key, or one its user added with `module source add URL KEY`); a manifest
   that does not verify is refused;
2. refuses a manifest whose `issued` is lower than the highest it has seen from
   that key, so a mirror cannot replay an old list to bring back an old version;
3. checks each downloaded file's size and SHA-256 against its line before it
   writes the file into place (a new file, then a rename).

**Version 2 and key sets** (spec/stable.md 12.7). A source signed by a key set
also holds `333-manifest-2.txt` and `333-manifest-2.sig`:

```text
333-manifest 2
issued <unix seconds>
file <program> <version> <target> <size> <sha256> <sha3-256> <blake2s-256>
```

- each digest is 64 hex digits, plain over the file's bytes;
- `333-manifest-2.sig` holds one record per key of the set: the scheme byte,
  the signature's length (u32 BE) and the signature, under `333.v2.manifest`;
- a key set's text form is `333keys:1:<hex>,2:<hex>,4:<hex>` (SLH-DSA-SHA2-256s,
  SLH-DSA-SHAKE-256s, LMS over BLAKE2s of height 15).

A downloader that trusts a key set (the program's built-in one, or one whose
first key is a source key it trusts) reads version 2 only: it takes the
manifest only with a valid signature by every key of the set, and a file only
when its size and all three digests match. Whoever breaks one family forges
that family's signature and matches that family's digest, and still lacks the
other two. A source keeps publishing version 1 beside version 2 while builds
before 0.12 read it.

## 4. The manager (default)

- Nothing changes by itself. Every add, update, reinstall and removal is a
  command the user typed; a node never updates a module or itself on its own.
  333 Standard is brought to a newer version as a whole (section 8): when its user
  presses the button, or while its window is closed when they chose that.
- A module updates only from the key it was installed with, and only to a
  higher version. Reinstall fetches the same version again; a source that no
  longer has it is refused rather than moved to another version.
- `module add ./FILE` installs a file from disk only with its source's signed
  manifest beside it, from a key the user trusts.
- Downloads use `curl` (or `wget`) from the machine: the node carries no HTTPS.
  Once a Tor module is installed, every download goes through its SOCKS port
  (`socks5h`, so names resolve inside Tor) and waits until it is ready; only
  the first Tor module itself is fetched directly. While the home is held
  (below), nothing is downloaded.
- **The way of a home.** How a node connects (directly, through a Tor module, or
  through a VPN alone) is a property of its home, written in the file `way`, and
  not of what happens to be installed: connecting directly shows this computer's
  address and ties it to the name used through Tor or a VPN, which cannot be
  undone. So a direct connection starts only by the user's own choice, made after
  being told what others then see (`333-nano direct` says it, `333-nano direct
  yes` does it; `--direct` with a new node, `--node`, or `restore`; 333 Standard
  asks in its window). A Tor module switched off, removed, lost or broken, the VPN
  lock taken off (`vpn off`), settings that are missing or cannot be read, a copy
  of the home, a restore from the backup, an update or a restart chooses nothing.
  Until the way's Tor module or VPN is back, or the user chooses another way, the
  node is **held**: no connection, no name looked up, no router asked, no beacon,
  no download, and the modules beside it get a proxy that refuses everything
  (`vpn-proxy` in their Setup). `333-nano status` and 333 Standard say why and what
  ends it. A home that ran through Tor is held also while a VPN is there: its name
  would be tied to the VPN's address.
- **The kill switch.** That a node whose Tor or VPN is gone is held is its kill
  switch: on in every home, and its user's to turn off for the way the home goes
  now (`333-nano kill-switch off`; through Tor `off` only says what others can see
  then, and `off yes` does it; 333 Standard asks in its window). Off, the node goes
  on directly while its Tor or VPN is gone, and back to it once it is there. It is
  off only while the file `kill-switch` is one whole line that repeats the last line
  of `way` byte for byte: a file missing, cut short or broken, a `way` that is
  missing or changed, and another way chosen all mean on, also in a node that is
  going directly at that moment, which reads both files at every tick (500 ms). A
  release that knows no kill switch does not read the file and holds.
- The node waits before it goes directly, so a short break does not show the
  address: 10 seconds for a VPN, 20 for a Tor module that was ready in this run, 180
  for one that is starting, none where no Tor module is on. Meanwhile its own sockets
  stay shut as in a held node, so it asks no router, sends no beacon, searches no
  BitTorrent DHT and takes no connection from outside. What goes out goes through
  one SOCKS5 port of the node on loopback, which its own dials and the programs
  beside it use as they use Tor's (`way-now` in `status`, `stable.md` 10). Names are
  asked of the resolvers of the VPN lock, not of the machine's, and an onion address
  of nobody. Tor through a VPN goes through that VPN alone while only Tor is gone.
- Turning the kill switch on shuts that port, ends every connection, dial and
  question in it, and then answers `reloaded`: from then on nothing leaves. The same
  happens within a tick when either file is lost.
- What the operating system sends by itself is not the node's to stop. When a VPN is
  back, a late packet of a connection that ended with it can come in through the
  tunnel, and the system may refuse it with one TCP RST on the machine's ordinary
  road, from the tunnel's inner address: no data of 333 and not the machine's address,
  but it names the node it answers.
- One rule says how a program beside the node reaches outside
  (`n333_modkit::way::out`): directly only in a home whose way is direct; else through
  the proxy of its Tor module or VPN; else, with the kill switch off, through the port
  the running node names; else not at all.
- A home without the file (made by 0.333.0 or before) is read once and the file
  written: a Tor module that is on, or the VPN lock, is its way. It is held, and
  its user asked once, where Tor was ever set up in it (`modules/tor/` or
  `modules/arti/` is there), where the newest address record of its own name
  states an onion address, or where it has a name but its settings are missing or
  it never ran here. Any other goes on directly, as it did.
- `update rollback` does not put back a release without this rule (0.333.0 and
  before) unless the way is direct. Removing a Tor module keeps its program as an
  update keeps the version it replaces, so `module add NAME` brings it back
  without a download.
- What a download tells the source, and only the source (none of it reaches
  the network's nodes, whose messages carry no machine information:
  `stable.md` section 7): the file's name, whose `<target>` names the
  architecture and the system, as it must; the User-Agent of `curl` or `wget`;
  `333-mod-update` as the User-Agent of the update and share modules. Through a Tor module the
  source sees a Tor exit, not the machine's address.
- One Tor module at a time. Adding or removing one restarts the node, because
  it changes how the node listens and dials.
- An update keeps the version it replaced; `module rollback NAME` and
  `update rollback` put it back (and keep the replaced one, so a second
  rollback goes forward again). A rollback is the user's command too.
- The module `update` looks for new versions on its own schedule (every 333
  minutes by default, `module set update minutes N`; a home may still say `every HOURS`) at each trusted source and at mirrors the user lists
  (`module set update mirror URL`), checks each manifest as in section 3,
  downloads newer files into `modules/staged/` (resuming a part an earlier try
  left) and states a `notice` naming the command that installs them. It never
  installs: the manager takes a staged file only when the user asks for that
  version, and checks it again. Beside a node that is part of an installed 333
  Standard it looks for a newer 333 Standard instead of the node and modules of the
  official source, which come with the app; modules of other sources it looks for as
  before.

## 5. Tor mode (default; design 11.2)

While a Tor module is installed:

- the node listens on a loopback port only, which the onion service forwards
  to, and states only its onion address;
- beacons and BitTorrent DHT rendezvous are off;
- every dial goes through the module's SOCKS port, names resolve inside Tor,
  and each peer gets its own circuit (SOCKS user name = the target);
- meeting points are only read (a visit through Tor leaves no record, since the
  meeting point would see the exit's address);
- while the module is not ready the node dials nobody: there is no direct
  fallback.
- `333-mod-arti` writes which Tor servers its connections go through into its data
  folder, for its owner to read: `circuits`, a line `onion <address> ...` or
  `exit <address> ...` for each, the server nearest this machine first. A node
  connects for seconds at a time, so the ways its last connections took, at most 24,
  follow with `past ` before them. A file
  `new-circuits` put beside it is taken away within a second, and every connection
  is ended: the node makes them again, each on a new circuit. Both are gone when the
  module ends. The `tor` program that `333-mod-tor` runs keeps its circuits to itself.

## 6. The whole copy (protocol)

A release carries one more thing: all of 333 as a folder a person hands to
another without the internet. It is a folder named `333-<version>`, or the same
folder as `333-copy.zip`. It is public and the same for everyone: a program that
hands it on writes the signed files and nothing else, so nothing of the person
handing it on is in it, a copy is never inside a copy, and the tenth copy is the
first byte for byte.

| path | what |
|---|---|
| `START-HERE.html` | how to check, install, start and hand on, in every language of the app (until 0.333.6 also `START-HERE.ko.html`) |
| `install/` | 333 Standard for each system |
| `nano/` | the node and its modules for each system, with the manifests of section 3 |
| `board/` | the ESP32-S3 images |
| `read/` | the Scripture and the other writings, as pages and as text, and from 0.333.2 `333-news.txt`, what the version made better (section 8) |
| `plugins/` | the plugins 333 makes, with the list the app shows them from (`plugins.md`, section 9) |
| `source/333-<version>.tar.gz` | the source of the release |
| `app/` | the signed list of installed apps (section 7), from 0.333.2 |
| `LICENSE`, `NOTICE`, `THIRD-PARTY.md`, `SHA256SUMS` | as in the release |
| `333-copy.txt`, `333-copy.sig` | the list and its signature |

`333-copy.txt` is UTF-8, one field per line, each line ended by a newline:

```
333-copy 1
version <version>
issued <Unix seconds>
file <size> <SHA-256> <SHA3-256> <BLAKE2s-256> <path>
...
```

- The digests are lowercase hexadecimal. The files stand in the order of their
  paths, each once. A path is relative, with `/` between its parts, and holds
  only names every system can write: at most 6 parts, each of 1 to 100 of
  `a-z`, `A-Z`, `0-9`, `.`, `_` and `-`, not starting or ending with a dot and
  not a device name of Windows (`con`, `nul`, `com1`).
  `333-copy.txt` and `333-copy.sig` are not in the list.
- `333-copy.sig` is the signature of the list by the key set of section 3, made
  and checked as `333-manifest-2.sig` is. The first line keeps a list and a
  manifest apart: neither reads as the other.
- A program checks the signature first, then every file against all three
  digests. A file with other bytes than the list says is never kept or handed on,
  and neither is a file the list does not name.
- Some of a copy is a copy too: the signed list whole, some of the files it names,
  and a `START-HERE` of its own. Handed on for one kind of computer it is named
  `333-<version>-windows`, `-mac`, `-linux` or `-nano`. A reader before 0.333.2
  takes only a whole copy.
- What lies in a copy and is not in its list stays where it is, and the person
  is told. 333's files are taken all the same. A file is called planted, and the
  person warned not to open it, when somebody could take it for 333's: any file in
  `app/`, `board/`, `install/`, `nano/`, `plugins/`, `read/` or `source/`, a link, a file whose
  name starts like one of 333's own, and a file of any kind but photos, sound,
  film, plain text and documents. The others are a person's own. What a desktop or
  a drive leaves by itself (`.DS_Store`, `Thumbs.db`) is passed over. A zip file
  that holds two files of one name is refused, since two programs can unpack it
  differently.
- The checking keys come from the program that checks. A person who has no 333
  yet compares the SHA-256 of their installer with `SHA256SUMS` on the release's
  page, or with the number the 333 of somebody else shows (`333-nano share
  numbers`). A number from whoever handed the file over proves nothing: who
  changes a file can change the number beside it.

## 7. An installed app handed on (protocol)

A computer with 333 Standard and no internet holds all another of its kind needs:
the app itself. It is handed on as the folder or zip file
`333-<version>-app-<linux|mac|windows>-<arch>`, holding `START-HERE.html`,
`LICENSE`, `NOTICE` and the app: in the folder `app/`, laid out
as the Windows installer lays it out on every system but the Mac, where it is
`333 Standard.app`. It runs from there. On Linux `sh app/install.sh` puts it in the
person's own folder and in their list of apps, without a password. A node alone is
handed on as `333-<version>-nano-linux-<arch>`: `333-nano` and its released modules.

What goes in is chosen by name, never by leaving things out: the programs, the
modules of the signed manifest, the board images, the plugins 333 makes (`plugins.md`,
section 9), the notices. A file of any other
name in the app's folder is not read, and nothing of the node's home is. The same
app makes the same bytes on every computer, and an app that was handed on makes
them again.

`333-app.txt` and `333-app.sig`, attached to the release, list the files of the
installed app of every system. The form is that of `333-copy.txt` with `333-app 1`
as the first line and the target first in every path
(`x86_64-linux/333-standard`, `aarch64-macos/Contents/MacOS/333-nano`), signed by
the key set of section 3. The packages workflow makes `333-app-<target>.txt` for each
system from what it packs; `n333-sign app` checks the node and the modules in them
against the signed manifest and signs them as one.

- The list cannot be inside the app: on a Mac it would change the seal it has to
  describe. A program that has the internet when somebody opens its export page
  downloads it, keeps it, and puts it beside every app it hands on.
- A reader checks an app against the list that came with it, one it keeps, or one it
  downloads. With none of them it says the app is not checked yet and does not
  keep it; it does the same for a release older than 0.333.2, which has no such list.
- Before an app is handed on, its node and modules are checked against the signed
  manifest it carries, and all of it against the list when that is known. Changed
  files are not handed on.

The module `share` (default) does all of this. `share export WHAT FOLDER [--folder]`
writes one file (or a folder), and WHAT is `same` (this computer's own app, no
internet needed), `windows`, `mac`, `linux`, `nano` or `all`; what is not here is
downloaded first, and only that. It never replaces what is there, and takes away an
unfinished file. `share get [WHAT]` downloads for later, resumed where it stopped.
`share take PATH` checks what somebody handed over and keeps what is genuine; `share
check PATH` only checks. `share numbers` shows the SHA-256 of each installer,
`share read` prints the writings, `share give FOLDER [--zip]` writes the whole kept
copy, `share forget` deletes what is kept. Downloads go the way the node goes: with
Tor or a VPN chosen and off, nothing leaves. The window asks which release is the
newest when its export page is opened, at most once a day. Switched on, the module
looks for a newer copy once a day and downloads it.

## 8. A newer 333 Standard (default)

An installed 333 Standard is brought to a newer version by its system's own
installer file, from inside its window. What decides whether a file may be installed
is the signed list of the whole copy (section 6), `333-copy.txt` with
`333-copy.sig`: it names every installer of a release with its size and three digests
under the three signatures of the key set. The files are attached to each release;
nothing else is asked of a server.

**Looking.** The module `update` fetches the list from
`releases/latest/download/` (and from mirrors the user lists), on its own schedule and
when the window asks (`333-nano update --lines look`). It takes a list only with all
three signatures, and passes over one issued before the newest it has seen. When its
version is higher it fetches `333-news.txt` too:

```
333-news 1
version <version>
en <what is better; a line each, of which the window shows three>
ko <the same in Korean>
```

The words are shown only when the signed list names this very file. What was found
lies in `modules/update/app/` in the home (`state`), where the window reads it. With the window
closed the system shows one notice for each version. The same look asks for newer plugins
(`plugins.md`, section 7), and one notice tells of both. `module set update app no` and
`plugins no` (two switches in the window) end the looking by itself for each, and with
the app's that at other trusted sources; `333-nano update look` still asks. Switching the
module `update` off ends all of it.

A look that gets no answer is made again after 10 minutes, then after twice as long each
time, up to the usual time.

**Downloading.** `333-nano update --lines get` fetches the installer for this system
into `modules/update/app/<version>/`, resumed where it stopped, and beside it the one of the
version that runs, to go back to. A file with other bytes than the list says is
deleted. All of this goes the way the node goes: with Tor or a VPN chosen and off,
nothing leaves.

**Installing.** `333-install`, a program inside the app, installs and does nothing
else. It takes no word for what it is handed: it reads the list, the signatures and
the installer itself, with the keys built into it, and refuses

- a list without all three signatures, or a file that differs from its line in size
  or any digest;
- a file the list names for another system or another kind of package;
- a version that is not higher than the installed one, and a list older than the
  newest it has installed from. The installed version itself goes in again only where
  a computer that went off left it half in: programs of two versions, or a package
  manager that lists two or none.

What it checked is what is installed. It reads the file once into memory, checks
those bytes, writes them to a new file only it can write to, and hands the system that
one: on Linux in `/var/lib/333-standard`, a folder of root; on a Mac in a new folder
closed to others; on Windows a file it holds open so that nobody can change it, checked
again through that handle. Changing the downloaded file afterwards changes nothing.

| system | how it is installed | who allows it |
|---|---|---|
| Fedora, RHEL, openSUSE | `rpm -U FILE` | polkit's window |
| Debian, Ubuntu | `apt-get install FILE` with no source | polkit's window |
| Arch | `pacman -U FILE` with no repository | polkit's window |
| macOS | the app in the disk image changes places with the installed one in one step (`renamex_np`) | macOS's window, only where the folder is not the user's |
| Windows | the installer, for this user alone | nobody |

On Linux the package manager installs it, so the system goes on knowing what it has,
and it is asked for nothing on the network. Each package says its kind in
`/usr/lib/333/package`. A 333 Standard without that file came from the system's own
packages: the window says a newer version is out and leaves it to them. pacman writes
files one by one, so after a cut that file can be missing; an entry for 333 Standard in
`/var/lib/pacman/local` that is not whole, or that names the file, says the kind then. An app handed
on as files (section 7) is told to download an installer. polkit's window is asked for
two programs: `/usr/lib/333/update`, which can only install a newer version 333
signed, and `/usr/lib/333/333-install`, which goes back or changes the choice below.

**After it.** `333-install` runs the new programs; when they do not say their version
it puts the installer before back. The new window writes that it is open, and only
then does the old one close. When it does not open within a minute, Windows goes back
by itself and the other systems offer it. The node starts again as the new version. The
home is not touched by any of this: a name, its keys, its backup and the settings are
in no installer and in no place an installer writes to, so a power cut on the way costs
at most the change of version, which the next try finishes. rpm and dpkg put the files in
place at once, so the programs run after any cut. pacman takes the old files away and
writes the new ones one by one, and a cut in that moment can leave the app without its
programs, the name and the settings untouched. Then, as root, with the installer that was
downloaded or a new one:

```sh
rm -f /var/lib/pacman/db.lck
rm -rf /var/lib/pacman/local/333-standard-*
pacman -U --overwrite 'usr/*' 333-standard-x86_64.pkg.tar.zst
```

**Going back.** The installer of the version before is kept, and its signature checked
again when it is used. A version gone back from or put off is not offered again; the
next one is. The modules go back with the app (`module rollback`).

**By itself.** `module set update auto yes` (a switch in the window, off to begin with)
installs a newer version while the window is closed, and tells the user afterwards. On
Linux switching it on asks for the password once and writes a polkit rule that lets
this user alone run `/usr/lib/333/update` without one; switching it off, or removing
the package, takes the rule away. An update that fails this way is told of and not
tried again by itself.

## 9. Putting 333 back, and taking it away (default)

Three commands, which the window's page runs too, with `--lines` for one fact a line.
Without `yes` each says what it would do, by name, folder and size, and does nothing.

**`333-nano reset settings`** sets the lines of `settings` back to their first values,
the kill switch to on among them. What is no setting stays: `net`, `genesis` and the
rest that say which network the name is known in, what the name says of itself, and
where the history this home keeps lies. How the home connects stays too, since a name
used through Tor or a VPN that went over to a direct connection would be seen together
with this computer's address. In a network of one's own the lines that lead there stay
(`seed`, `listen`, `nearby`). `crates/run-std/src/reset.rs` has the whole table.

**`333-nano reset all [backups]`** stops the node and empties the home. What goes is
told by name: a file whose name 333 never gives is somebody's own and is left, a link
is removed itself and never followed, and a folder that is no home, or that holds the
user's own folder, is refused. The file `clearing` is written first and goes last:

```
clearing 1
backup <file>      one line for each backup that goes too
```

Whoever finds it, the nano or the window, goes on emptying before anything else. A
backup kept inside the home alone is put into `333-backups` first, unless it goes too.
What the network keeps of the name stays with the network: other believers see it fall
silent. `333-nano retire` ends a name.

**`333-nano uninstall [data [backups]]`** stops every node that runs on this program,
takes their registrations with the system away, and removes the app the way it came:

| came as | removed by | who allows it |
|---|---|---|
| rpm, deb, Arch package | `333-install remove`: `rpm -e`, `apt-get purge` or `pacman -R`, then the polkit rule and `/var/lib/333-standard` | polkit's window, `sudo` in a terminal |
| Windows installer | its own uninstaller, once the window has closed | nobody |
| macOS app | the folder of the app | macOS's window, only where the folder is not the user's |
| `install.sh`, a program alone | its own files | nobody |
| anything else | nothing: what to type or delete is said | |

The home goes only after the app is gone, so a window for the password that is closed
leaves everything as it was. On Windows it goes first, because the uninstaller ends the
program that would do it.

**Removed by the system instead.** The packages' scripts run `333-install leave`, which
stops each running node as its own user; the Windows uninstaller runs `333-nano stop
all`. Should that fail, a node looks for its own program every minute and, when it was
not there three times, takes its registration away and ends. The unit of systemd says
`ConditionPathExists` of the program, so one that stayed starts nothing.
