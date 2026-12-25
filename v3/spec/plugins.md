# 333 v3: plugins

A plugin is one file, `NAME.333plugin`, that adds to 333 Standard, changes it, or
takes parts of it away. Its user installs it from the file with no internet, turns it
or any part of it off, and takes it out again. This file says what the file is, what
the app does with it and what it never lets it do. How to make one is in the guide the
app writes for makers (`standard/plugin/sample/GUIDE.md`, the "Make a plugin" button);
the names a plugin can use are in `standard/plugin/src/names.rs`, and the guide lists
them.

Each rule is **format** (another app that reads plugins must do the same), **default**
(what this app does) or **choice** (what its user sets), as in `entry.md`. A node
without a window reads no plugin.

## 1. The file (format)

A `.333plugin` is a ZIP archive with `plugin.toml` at its top. Entries are stored or
deflated. A folder with the same files is the same plugin while it is being made.

`plugin.toml` says `format = 1`, an `id` (`a-z`, `0-9`, `-`, `.`, at most 64), a `name`, a
`version`, what it is `about`, a `picture`, the address of its newer versions (`updates`,
section 7), and any number of `[[module]]` up to 2000. An app of 0.333.7 or before does not
know `updates` and refuses a plugin that has it.
Each module has an `id` of its own, a `kind`, a `name` and an `about`, a `group` it is
listed under, `needs` (modules it does not work without) and `on = false` when it starts
switched off. A text is one string, or one for each language.

| kind | what it does |
|---|---|
| `settings` | gives settings of the app a value |
| `remove` | takes features of the app away |
| `keep` | keeps features that another plugin would take away, and brings those the app has but does not show by itself |
| `manual` | a page in the app's manual |
| `words` | words of the app said another way, or a language, with its font |
| `screen` | a screen of the app's own parts, or one a program draws |
| `program` | a program (section 5) |
| `look` | how the window looks: a `folder` with a `look.toml` (`look.md`) |
| `plugin` | another plugin, whole, inside this one |

**A newer format.** An app that meets a `kind` it does not know, or a higher `format`,
says which modules do not work and uses the others. It never guesses.

**What is refused.** Anything that is not plainly a plugin is refused whole, before any
of it is used: a name with `..`, a backslash, a drive, a leading `/`, a control letter,
or a name some system cannot write; two entries that are one file where letters have no
case; a link; an entry that is larger than it says; more than 4,096 files, 256 MB
packed or 512 MB unpacked, a file over 128 MB, a text over 4 MB; plugins more than 4
deep; a picture over 4096 pixels a side; a font over 48 MB or one with a letter that
cannot be drawn; a program that does not load.

## 2. The maker's signature (format)

`plugin.sig` is optional: the maker's public key, a line feed, and a signature in hex
with 333's own key schemes (`modules.md`, section 3). What is signed is
`333-plugin 1 ` and the hash, under the name `333.v3.plugin-files`, of the list
`333-plugin-files 1` with a line `<sha256> <size> <name>` for every other file in the
order of their names. A plugin whose files are not the ones signed is refused.

A signature says one thing: the same key made this file and the one before it. It does
not say who holds the key, and the app does not call it verified. So:

- A plugin that is installed is replaced only by one with the same key. A file with
  another key is another maker's and is refused under that id until the first is taken
  out. A maker who means to change keys names the new one in `next` in a version signed
  with the old one; the app then takes a version signed with either.
- A lower version than the one installed is refused too, also from a file, until the
  installed one is taken out. Going back is section 7's.
- A file with no signature can be installed. The app says that nobody can tell who made
  it.
- 333's own key is the first key of its releases (`modkit::OFFICIAL_KEY`). Only a file
  it signed is shown as made by needmoretruth, and only there does the app leave out its warning
  that what follows is the user's own responsibility.

## 3. Whose value a setting has (default)

What the user set by hand wins over every plugin, whenever they set it. Then the plugin
highest in the list. Then what was there before the plugins, and the app's default.

The app does not ask which values are the user's; it sees it. It writes down what a
plugin put in a setting and what was there before; a setting that says something else
since was changed by its user, in the window, with `333-nano` or in the file. When a
plugin goes, only the settings that still say what it put there go back.

A look is one thing, not many settings, and the one asked for last is worn: a plugin's
once it is installed or switched on, and the user's own once it was tried and kept while
the plugin is on (`spec/look.md`).

Two values stay when the plugin that gave them goes, because taking them back would show
others the user's address with no word from the user: the connection through Tor, and
the kill switch on. The app says that Tor stays, on the spot, with one button back to the
name and the connection from before (section 6).

## 4. What a plugin takes away (default)

Every feature of the app has a name (`FEATURES`). One that is taken away is not hidden:
its module is not started, its loop does not run, its picture is not placed and nothing
is asked of the network for it. The user sees which plugin took it and can have it back
on its own, whatever the plugin says (**choice**).

A plugin can never take away or change:

- the line that says how the node is connected and whether others see the user's IP
  address, and what stops leaving when Tor or the VPN is gone. Another plugin's words do
  not reach these lines, in any language, unless needmoretruth signed it;
- the page where plugins are turned on and off;
- the backup of the user's name, and the key of the name itself, which no module of any
  kind reads.

Three values are asked of the user on their own before a plugin can give them, apart
from the "Install" button: connecting directly, the kill switch off, encryption off.
Each says in words what others then see.

## 5. Programs (format)

A program is a script in Rhai (`.rhai`) or a module in WebAssembly (`.wasm`, `.wat`).
It hears events and says what it wants, one JSON object at a time; the guide has them
all. A WebAssembly module exports `memory`, `alloc(size) -> pointer` and
`hear(pointer, size)`, and imports `say(pointer, size)` from the module `333`. It is given
nothing else: no WASI, no file, no clock, no socket.

**Shut in.** Each program runs in a process of its own, `333-plugin run`, started by the
window and ended with it. The engine is an interpreter that makes no machine code. The
process has at most the memory the plugin names (64 MB when it names none, 1 GB at the
most), and a program that takes longer than 5 seconds over one event is ended. Its
end ends nothing else.

**What it may use** is written in the plugin, shown to the user before it is installed,
and checked in that process each time:

| `allow` | what it opens |
|---|---|
| `facts` | what the app knows of the node (`FACTS`) |
| `internet:HOST` | HTTPS requests to that host, `internet:*` to any on the internet at large, by the way the node connects now (`modules.md`, section 4): never past Tor, the VPN, or a node that waits for its user. A redirect to a host that is not named is not followed |
| `near:HOST:PORT` | plain requests to that address on this computer or in the home |
| `settings` | giving settings a value, one below the user's own choice; the three of section 4 never |
| `notice` | the desktop's notices |
| `circuits` | the addresses of the Tor servers each connection goes through, and those the last ones went through (`open` false; `modules.md`, section 5), and leaving them for new ones |
| `messages` | messages between believers, where the node has them |

A program always has one folder of its own, of at most the size it names (64 MB when it
names none), and no other.

What is not named there is refused, and the program hears that it was.

**An ordinary program** (`native`) can be brought for a system too. Nothing shuts it in:
it can read every file of its user and need not go through Tor. The app says exactly
that and asks on its own, for each. "Install" is not a yes to it.

## 6. Installing (default)

The window hands the file to `333-plugin open`, a process of its own with an end to its
time and memory, which checks it as section 1 says and lays the opened files in a new
folder. Pictures are turned into plain pixels and fonts read through once there, so the
window reads no picture or font of a stranger that was not read before. Then the window
shows what the plugin says of itself (`about`), what it adds, changes and takes away, and
the list of its modules, each of which can be switched off before anything of it runs. What
one module needs goes with it.

What is told before the button depends on whose it is:

| | in sight | behind a press |
|---|---|---|
| signed by 333's release key | `about`, what only the user can answer, the button | what changes, what its programs may use, the modules |
| anybody else's | `about`, what changes, what its programs may use, whose risk it is, what only the user can answer, the button | the modules |

A change of a setting is told by what its user will notice ("Other believers do not see your
IP address"), and what the setting is called stands small under it. Every value a plugin can
give has such a sentence. The `about` of a plugin 333 releases is never empty and at most
240 letters, since it is all most people read.

The connection never goes direct for a moment on the way. The way is written first
(`<home>/way`), as when its user changes it by hand, and the node reads it before it opens
anything.

**A new name.** When a plugin moves a node from a direct connection to Tor, installed or
switched on again, the app asks which name to go on under, because others have already
seen the present one beside the user's IP address. Picked for the user are, in this order:
the name the node last used on Tor, so that switching a plugin off and on does not make a
believer begin again; a new name.

**Names put away.** The name the node does not run is in `<home>/names/<when>/`, laid out
as a home of its own: the identity, its journal, its prayers, its backup, the keys and the
address of its onion service, its settings (affiliation, message, the addresses it is
reached by) and how it connected (`way`). None of these stays in the home when another
name comes, or others could tell that the two are one. The settings of the computer, the
modules and the contacts file are not of a name and stay.

A name and the way it goes are changed together, while the node is off:

- to a name that went through Tor: first the way, then the name;
- to a name that connected directly or through a VPN: first the name, then the way.

So a name others saw only through Tor is never in the home while the way is a direct one.
What is begun is written down first (`names/moving`): `out DIR` while the present name
leaves, `in DIR FROM` while the other comes. The identity leaves first and comes last, so
the home never holds half a name with an identity. A change that fails, or that was cut
short and is found when the window opens, is taken back: the name before it runs again,
and the other is where it was. A change that cannot be taken back leaves the node off.

`names/before` holds the name that connected directly when a plugin moved the node to Tor.
While Tor is on, no plugin wants it and that name is still here, the page of the plugins
offers the way back. It is deleted once the node connects directly or the user stays. The
names themselves stay, listed with the user's own name, where each can be used again.

**The window that does not open.** The app writes down that it is opening with plugins.
Twice in a row without getting to 8 seconds, it opens the third time with every plugin
off and says so. They stay installed.

## 7. Newer versions

**Where they come from (format).** For a plugin needmoretruth signed, from the signed list
of 333's newest release (section 9). For any other, from the address its maker wrote in it:

```toml
updates = "https://example.org/333/my-plugin.txt"
```

It is `https` at the usual port, a public name and not an address of a home, and it ends in
the name of a text file. What it answers is made by `333-plugin pack FOLDER FILE KEY`:

```
333-plugin-update 1
id my-plugin
version 1.1.0
file my-plugin.333plugin
size 20480
sha256 <hex>
key <the maker's key>
sig <hex>
```

The signature, with the schemes of section 2, is over the lines before `key`. The text is
taken only when its key is the one the plugin was installed with (or the one that version
named in `next`) and its `id` is the plugin's. `file` is beside the text at the same
address, and is opened only with the size and the hash the text gives; then its own
signature is checked as for any file. A plugin with neither a signature nor an address is
updated from a file, and the app says so.

**Looking (default).** The module `update` looks two minutes after the node starts and
every 333 minutes, with the window open or closed, for the app and the plugins at once. A
window that opens looks as well, unless the node did in the last three minutes. The list of
the release is always read whole and compared on this computer, so nobody learns which
plugins are installed. A maker's address is asked only while the plugin is on: whoever
owns it sees the address of the computer that asks, or the Tor exit or VPN it goes through,
and the app says so before the plugin is installed. Everything goes the way the node goes, and
nothing leaves while that way is held (`modules.md`, section 4).

**Telling (default).** One notice names the app and every plugin with a newer version, each
version once. With the window open its foot says it instead.

**Choices.** Looking for the app and looking for the plugins are switched off apart. Off,
nothing is asked by itself: not by the node, not by a window that opens, not by the page of
the plugins, whose list then has a button. "Check now" asks at any time. Newer plugins can
install themselves while no window is open. That is off to begin with: a change of what a
stranger's program does should be seen before it happens. It never installs one that
does something new, or has an ordinary program in it.

**Putting it in (default).** What the user switched on and off, the place in the list, and
what its programs saved go on. An update that does something the version before did not is
shown first, with only that at the top, and asked about: a module that was not there, a
permission more, a feature more taken away, a larger folder, another address for its newer
versions. Another value of a setting it gave before is not one of these, unless it is one of
the three of section 4. An update without any of it is put in at the press of the button.

**Going back (default).** The file it replaced stays in `<home>/plugins/before/`, one for
each plugin. Going back puts it in again and keeps the switches; what its programs saved
stays as it is now. The version that was left is neither told of nor installed by itself
again; the next one is.

`333-nano update look`, `status`, `plugin ID` and `back ID` do the same without a window.

## 8. Handing plugins on (default)

What is on now, with every switch as it stands, can be saved as one new `.333plugin`:
the plugins inside it are the files they came as, so their makers' signatures still hold,
and the file is signed with a key of this home, made the first time
(`<home>/plugins/key`). Settings the user changed by hand can go in it; that is off
until they choose it, and addresses, the affiliation and the message never do.

## 9. The plugins 333 makes (protocol)

They are plugins like any other: the app knows nothing of what is in them. Their source is
`plugins/`. A release carries, beside the installers and named by its signed list (`modules.md`,
section 6):

| file | what |
|---|---|
| `333-plugins.txt` | a line `ID JSON` for each, in the order they are shown: `id`, `version`, `name`, `about` |
| `ID.333plugin` | the plugin, signed with 333's first release key |
| `ID.png`, `ID.ko.png` | its picture, and the one shown in another language |

Since 0.333.8 every app carries them too, in the folder `plugins/` beside its modules: the
list and each `ID.333plugin`, the same bytes. The app puts them into a home **switched off**,
so one press turns one on without the internet, and:

- one that is already there keeps its switches, and becomes the app's version when that is
  the newer one; the version before stays to go back to, as after any update (section 7);
- one its user removed is not put back by itself; the page offers to;
- one with the same id and another maker's key is left as it is (section 2).

In the whole copy they are in `plugins/` as well. The app reads the release's list when it
looks for newer versions, over the way the node goes, and gets a newer one when its user
presses the button or let it update by itself. List and plugin are checked against the
signed list before the app opens them, and the plugin's own signature again after it.
